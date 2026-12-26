#!/usr/bin/env bash
set -euo pipefail
export PATH=/usr/bin:/bin

package=$1
state=$2
game=$3
compiler=$4
proton="$5/files"
mesa=$6
prefix=$7
saves=$8
console=${9:-}
[[ -f "$game/game_scarlett_master.exe" ]]
[[ -x "$proton/bin/wine" ]]
[[ -c /dev/dri/renderD128 ]] || { echo 'Dispositivo de renderização AMD indisponível' >&2; exit 1; }

display_binds=()
if [[ -n "${WAYLAND_DISPLAY:-}" && -S "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/${WAYLAND_DISPLAY}" ]]; then
    display_binds=(--ro-bind "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/${WAYLAND_DISPLAY}" "/state/run/${WAYLAND_DISPLAY}"
                   --setenv WAYLAND_DISPLAY "$WAYLAND_DISPLAY")
elif [[ -n "${DISPLAY:-}" && -f "${XAUTHORITY:-}" ]]; then
    display_binds=(--ro-bind /tmp/.X11-unix /tmp/.X11-unix
                   --ro-bind "$XAUTHORITY" /auth
                   --setenv DISPLAY "$DISPLAY"
                   --setenv XAUTHORITY /auth)
else
    echo 'Nenhuma sessão gráfica Wayland ou X11 disponível' >&2
    exit 1
fi

mkdir -p "$state"/{home,cache,data,logs,run}
mkdir -p "$saves"
chmod 700 "$state/run"

save_binds=(--bind "$saves" /saves)
if [[ "$(basename -- "$saves")" == "0009000000000001" ]]; then
    save_title="7952987A"
    for entry in "$saves"/00000000-0000-0000-0000-0000????????; do
        if [[ -d "$entry" ]]; then
            base=$(basename -- "$entry")
            save_title="${base: -8}"
            save_title="${save_title^^}"
            break
        fi
    done
    mkdir -p "$state/data/$save_title/saves/0009000000000001"
    save_binds=(--bind "$state/data" /saves
                --bind "$saves" "/saves/$save_title/saves/0009000000000001")
fi
python3 -I - "$mesa" "$state/radv.json" <<'PYTHON'
import json, pathlib, sys
source = pathlib.Path(sys.argv[1]) / "share/vulkan/icd.d/radeon_icd.x86_64.json"
config = json.loads(source.read_text())
config["ICD"]["library_path"] = "/xmem-mesa/lib64/libvulkan_radeon.so"
pathlib.Path(sys.argv[2]).write_text(json.dumps(config))
PYTHON

storage_workers=$(( $(nproc) * 2 / 3 ))
if (( storage_workers < 4 )); then storage_workers=4; fi
if (( storage_workers > 16 )); then storage_workers=16; fi

audio=()
if [[ -S "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pulse/native" ]]; then
    audio=(--ro-bind "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pulse/native" /pulse-native
           --setenv PULSE_SERVER unix:/pulse-native)
fi

# Expose only joystick nodes and their matching udev records.
controller=()
shopt -s nullglob
declare -A seen_controller=()
for link in /dev/input/by-id/*-joystick /dev/input/by-path/*-joystick; do
    device=$(readlink -f -- "$link")
    if [[ ! -c "$device" || -n "${seen_controller[$device]:-}" ]]; then
        continue
    fi
    seen_controller["$device"]=1
    controller+=(--dev-bind "$device" "$device")
    read -r major minor < <(stat -Lc '%t %T' "$device")
    record="/run/udev/data/c$((16#$major)):$((16#$minor))"
    if [[ -r "$record" ]]; then
        controller+=(--ro-bind "$record" "$record")
    fi
done
printf 'Dispositivos de controle expostos: %s\n' "${#seen_controller[@]}"

exec bwrap --unshare-all --die-with-parent --clearenv \
    --ro-bind /usr /usr --ro-bind /etc /etc --ro-bind /sys /sys \
    --symlink usr/lib /lib --symlink usr/lib64 /lib64 --symlink usr/bin /bin \
    --proc /proc --dev /dev --tmpfs /tmp \
    --dev-bind /dev/dri/renderD128 /dev/dri/renderD128 \
    --ro-bind "$game" /game --ro-bind "$proton" /proton \
    --ro-bind "$package" /port --ro-bind "$compiler" /d3dcompiler_47.dll \
    --bind "$state" /state "${save_binds[@]}" --ro-bind "$mesa" /xmem-mesa --setenv VK_DRIVER_FILES /state/radv.json "${display_binds[@]}" "${audio[@]}" "${controller[@]}" \
    --setenv HOME /state/home --setenv PATH /usr/bin:/bin \
    --setenv XDG_CONFIG_HOME /state/home/.config --setenv XDG_DATA_HOME /state/home/.local/share \
    --setenv XDG_CACHE_HOME /state/cache --setenv XDG_RUNTIME_DIR /state/run \
    --setenv WINEPREFIX "/state/$prefix" --setenv WINESERVER /proton/bin/wineserver \
    --setenv LD_LIBRARY_PATH /proton/lib/x86_64-linux-gnu \
    --setenv WINEDEBUG "${PILOT_WINEDEBUG:--all}" \
    --setenv LARP_DATA_DIR 'Z:\saves' --setenv LARP_CACHE_DIR 'Z:\state\cache' \
    --setenv LARP_FSR_PATH 'Z:\port\bin\fsr' \
    --setenv LARP_AMD_GLASS_PREPASS 1 --setenv VKD3D_CONFIG pipeline_library_app_cache \
    --setenv LARP_DSTORAGE_WORKERS "$storage_workers" --setenv LARP_DSTORAGE_STAGING_MB 128 --setenv LARP_DSTORAGE_CACHE_GB 64 \
    --setenv LARP_CONSOLE "$console" \
    --chdir /port -- /usr/bin/bash -eu -c '
        opts=$(findmnt -no VFS-OPTIONS --target /game)
        [[ ",$opts," == *,ro,* && ",$opts," != *,rw,* ]]
        printf "Jogo montado somente para leitura: %s\n" "$opts"
        if [[ ! -f "$WINEPREFIX/system.reg" ]]; then
            WINEDLLOVERRIDES="mscoree,mshtml=d;winemenubuilder.exe=d" /proton/bin/wine wineboot -u
            /proton/bin/wineserver -w
        fi
        sys="$WINEPREFIX/drive_c/windows/system32"
        install -m 644 /proton/lib/wine/dxvk/x86_64-windows/dxgi.dll "$sys/dxgi.dll"
        for dll in d3d12.dll d3d12core.dll; do
            install -m 644 "/proton/lib/wine/vkd3d-proton/x86_64-windows/$dll" "$sys/$dll"
        done
        for dll in libvkd3d-1.dll libvkd3d-shader-1.dll libvkd3d-utils-1.dll; do
            if [[ -f "/proton/lib/vkd3d/x86_64-windows/$dll" ]]; then
                install -m 644 "/proton/lib/vkd3d/x86_64-windows/$dll" "$sys/$dll"
            fi
        done
        install -m 644 /d3dcompiler_47.dll "$sys/d3dcompiler_47.dll"
        /proton/bin/wine reg add "HKCU\Software\Wine\AppDefaults\larp.exe" /v Version /t REG_SZ /d win11 /f
        export WINEDLLOVERRIDES="dxgi,d3d12,d3d12core,d3dcompiler_47=n,b"
        console_args=()
        if [ -n "${LARP_CONSOLE:-}" ]; then console_args=(--console "$LARP_CONSOLE"); fi
        exec /proton/bin/wine /port/bin/larp.exe run "Z:\game\game_scarlett_master.exe" "${console_args[@]}" --execute
    '
