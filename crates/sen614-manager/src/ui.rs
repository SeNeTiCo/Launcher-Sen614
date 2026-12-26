use iced::{
    Alignment, Element, Length,
    widget::{Space, button, column, container, row, scrollable, text, text_input},
};
use sen614_core::services::data_dir;
use sen614_ui_kit::theme;

use crate::{
    config::AppKind,
    inventory::{AppInventory, Inventory},
};

#[derive(Debug, Clone)]
pub enum ManagerMessage {
    Close,
    Refresh,
    OpenDataPrompt(AppKind),
    DataPromptInput(String),
    BrowseDataDir,
    ConfirmDataPrompt,
    ResetDataDir,
    CancelDataPrompt,
    RequestRemove(AppKind, String),
    RequestEmptyTrash(AppKind),
    ConfirmAction,
    CancelConfirm,
}

#[derive(Debug, Clone)]
pub struct DataPrompt {
    pub app: AppKind,
    pub input: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub enum ConfirmDialog {
    Remove {
        app: AppKind,
        item_id: String,
        label: String,
    },
    EmptyTrash {
        app: AppKind,
        count: usize,
    },
}

#[derive(Debug, Default)]
pub struct ManagerState {
    pub open: bool,
    pub busy: bool,
    pub status: String,
    pub inventory: Option<Inventory>,
    pub data_prompt: Option<DataPrompt>,
    pub confirm: Option<ConfirmDialog>,
}

impl ManagerState {
    pub fn open_data_prompt(&mut self, app: AppKind, current: String) {
        self.confirm = None;
        self.data_prompt = Some(DataPrompt {
            app,
            input: current,
            error: None,
        });
    }

    pub fn close_data_prompt(&mut self) {
        self.data_prompt = None;
    }

    pub fn set_prompt_path(&mut self, path: String) {
        if let Some(prompt) = &mut self.data_prompt {
            prompt.input = path;
            prompt.error = None;
        }
    }

    pub fn set_prompt_error(&mut self, error: impl Into<String>) {
        if let Some(prompt) = &mut self.data_prompt {
            prompt.error = Some(error.into());
        }
    }

    pub fn request_remove(&mut self, app: AppKind, item_id: String, label: String) {
        self.data_prompt = None;
        self.confirm = Some(ConfirmDialog::Remove {
            app,
            item_id,
            label,
        });
    }

    pub fn request_empty_trash(&mut self, app: AppKind, count: usize) {
        self.data_prompt = None;
        self.confirm = Some(ConfirmDialog::EmptyTrash { app, count });
    }

    pub fn take_confirm(&mut self) -> Option<ConfirmDialog> {
        self.confirm.take()
    }
}

pub fn view_manager<'a>(state: &'a ManagerState, english: bool) -> Element<'a, ManagerMessage> {
    if let Some(prompt) = &state.data_prompt {
        return view_data_prompt(prompt, state.busy, english);
    }
    if let Some(confirm) = &state.confirm {
        return view_confirm(confirm, state.busy, english);
    }

    let title = if english {
        "Data & Storage Manager"
    } else {
        "Gerenciador de dados"
    };
    let subtitle = if english {
        "Manage data folders, tools, runtimes and ports downloaded by Sen614 for Hermes and Super Saiyajin 2. System packages (dnf/Polkit) are still installed by the system and do not change folder."
    } else {
        "Aqui você gerencia os dados, ferramentas, runtimes e ports baixados pelo Sen614 para o Hermes e o Super Saiyajin 2. Pacotes do sistema (dnf/Polkit) continuam sendo instalados pelo sistema e não mudam de pasta."
    };

    let refresh_btn = {
        let b = button(text(if english { "Refresh" } else { "Atualizar" }).size(12))
            .padding([8, 12])
            .style(theme::secondary_button);
        if state.busy {
            b
        } else {
            b.on_press(ManagerMessage::Refresh)
        }
    };
    let back_btn = button(text(if english { "Back" } else { "Voltar" }).size(12))
        .padding([8, 12])
        .style(theme::secondary_button)
        .on_press(ManagerMessage::Close);

    let mut body = column![
        row![
            text(title).size(22).color(theme::TEXT_PRIMARY),
            Space::new().width(Length::Fill),
            refresh_btn,
            Space::new().width(8),
            back_btn,
        ]
        .align_y(Alignment::Center),
        text(subtitle).size(12).color(theme::TEXT_MUTED),
    ]
    .spacing(12)
    .width(Length::Fixed(700.0));

    if !state.status.is_empty() {
        body = body.push(text(&state.status).size(13).color(theme::ACCENT_PURPLE));
    }

    if let Some(inv) = &state.inventory {
        body = body
            .push(view_app_section(&inv.hermes, state.busy, english))
            .push(view_app_section(&inv.fusion, state.busy, english));
    } else {
        body = body.push(
            text(if english {
                "Loading storage inventory…"
            } else {
                "Carregando inventário de dados…"
            })
            .size(13)
            .color(theme::TEXT_MUTED),
        );
    }

    centered_scroll(body.into())
}

fn view_app_section<'a>(
    section: &'a AppInventory,
    busy: bool,
    english: bool,
) -> Element<'a, ManagerMessage> {
    let change_btn = {
        let b = button(
            text(if english {
                "Change folder…"
            } else {
                "Alterar pasta…"
            })
            .size(12),
        )
        .padding([7, 12])
        .style(theme::purple_button);
        if busy {
            b
        } else {
            b.on_press(ManagerMessage::OpenDataPrompt(section.app))
        }
    };

    let free_label = if english {
        format!("{} free", data_dir::format_bytes(section.free_bytes))
    } else {
        format!("{} livres", data_dir::format_bytes(section.free_bytes))
    };

    let mut col = column![
        row![
            column![
                text(section.app.title()).size(16).color(theme::TEXT_PRIMARY),
                text(format!("{} · {free_label}", section.root.display()))
                    .size(11)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(2),
            Space::new().width(Length::Fill),
            change_btn,
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(8);

    for item in &section.items {
        let label = if english {
            item.label_en
        } else {
            item.label_pt
        };
        let desc = if english {
            item.description_en
        } else {
            item.description_pt
        };
        let size = if item.present {
            data_dir::format_bytes(item.size_bytes)
        } else if english {
            "Not present".into()
        } else {
            "Ausente".into()
        };
        let remove_btn = {
            let b = button(text(if english { "Remove" } else { "Remover" }).size(11))
                .padding([6, 10])
                .style(theme::secondary_button);
            if busy || !item.present {
                b
            } else {
                b.on_press(ManagerMessage::RequestRemove(section.app, item.id.clone()))
            }
        };
        col = col.push(
            row![
                column![
                    text(label).size(13).color(theme::TEXT_PRIMARY),
                    text(desc).size(11).color(theme::TEXT_MUTED),
                ]
                .spacing(2)
                .width(Length::Fill),
                text(size).size(12).color(theme::TEXT_MUTED),
                Space::new().width(8),
                remove_btn,
            ]
            .align_y(Alignment::Center),
        );
    }

    if !section.trash.is_empty() {
        let trash_bytes: u64 = section.trash.iter().map(|e| e.size_bytes).sum();
        let trash_info = if english {
            format!(
                "Trash: {} item(s) ({})",
                section.trash.len(),
                data_dir::format_bytes(trash_bytes)
            )
        } else {
            format!(
                "Lixeira: {} item(ns) ({})",
                section.trash.len(),
                data_dir::format_bytes(trash_bytes)
            )
        };
        let empty_btn = {
            let b = button(
                text(if english {
                    "Empty trash"
                } else {
                    "Esvaziar lixeira"
                })
                .size(11),
            )
            .padding([6, 10])
            .style(theme::secondary_button);
            if busy {
                b
            } else {
                b.on_press(ManagerMessage::RequestEmptyTrash(section.app))
            }
        };
        col = col.push(
            row![
                text(trash_info).size(12).color(theme::ACCENT_PURPLE),
                Space::new().width(Length::Fill),
                empty_btn,
            ]
            .align_y(Alignment::Center),
        );
    }

    container(col)
        .padding(14)
        .width(Length::Fill)
        .style(theme::card)
        .into()
}

fn view_data_prompt<'a>(
    prompt: &'a DataPrompt,
    busy: bool,
    english: bool,
) -> Element<'a, ManagerMessage> {
    let title = if english {
        format!("Data folder for {}", prompt.app.title())
    } else {
        format!("Pasta de dados do {}", prompt.app.title())
    };
    let hint = if english {
        "Choose a folder inside your home directory or a mounted external drive (/run/media, /media or /mnt)."
    } else {
        "Escolha uma pasta dentro da sua pasta pessoal ou em um disco externo montado (/run/media, /media ou /mnt)."
    };
    let placeholder = if english {
        "/path/to/folder"
    } else {
        "/caminho/para/pasta"
    };
    let input = text_input(placeholder, &prompt.input)
        .padding(10)
        .on_input(ManagerMessage::DataPromptInput);
    let browse = {
        let b = button(
            text(if english {
                "Choose folder…"
            } else {
                "Escolher pasta…"
            })
            .size(12),
        )
        .padding([9, 14])
        .style(theme::secondary_button);
        if busy {
            b
        } else {
            b.on_press(ManagerMessage::BrowseDataDir)
        }
    };
    let save = {
        let b = button(text(if english { "Save" } else { "Salvar" }).size(12))
            .padding([9, 16])
            .style(theme::purple_button);
        if busy {
            b
        } else {
            b.on_press(ManagerMessage::ConfirmDataPrompt)
        }
    };
    let reset = {
        let b = button(
            text(if english {
                "Use default"
            } else {
                "Usar padrão"
            })
            .size(12),
        )
        .padding([9, 14])
        .style(theme::secondary_button);
        if busy {
            b
        } else {
            b.on_press(ManagerMessage::ResetDataDir)
        }
    };
    let cancel = button(text(if english { "Cancel" } else { "Cancelar" }).size(12))
        .padding([9, 14])
        .style(theme::secondary_button)
        .on_press(ManagerMessage::CancelDataPrompt);

    let mut content = column![
        text(title).size(18).color(theme::TEXT_PRIMARY),
        text(hint).size(12).color(theme::TEXT_MUTED),
        input,
    ]
    .spacing(10);

    if let Some(error) = &prompt.error {
        content = content.push(text(error).size(12).color(theme::ACCENT_PURPLE));
    }

    content = content.push(
        row![browse, reset, Space::new().width(Length::Fill), cancel, save]
            .spacing(8)
            .align_y(Alignment::Center),
    );

    centered_scroll(
        container(content)
            .padding(20)
            .width(Length::Fixed(580.0))
            .style(theme::modal_card)
            .into(),
    )
}

fn view_confirm<'a>(
    dialog: &'a ConfirmDialog,
    busy: bool,
    english: bool,
) -> Element<'a, ManagerMessage> {
    let (title, body) = match dialog {
        ConfirmDialog::Remove { label, .. } => (
            if english {
                format!("Move {label} to trash?")
            } else {
                format!("Mover {label} para a lixeira?")
            },
            if english {
                "The item will be moved to .trash and can be restored until the trash is emptied. Saves and the game folder are not deleted."
            } else {
                "O item será movido para .trash e poderá ser restaurado até esvaziar a lixeira. Saves e a pasta do jogo não são apagados."
            },
        ),
        ConfirmDialog::EmptyTrash { count, .. } => (
            if english {
                format!("Empty trash ({count} item(s))?")
            } else {
                format!("Esvaziar lixeira ({count} item(ns))?")
            },
            if english {
                "This permanently deletes the items inside .trash."
            } else {
                "Esta ação apaga permanentemente os itens dentro de .trash."
            },
        ),
    };
    let confirm = {
        let b = button(text(if english { "Confirm" } else { "Confirmar" }).size(13))
            .padding([10, 16])
            .style(theme::purple_button);
        if busy {
            b
        } else {
            b.on_press(ManagerMessage::ConfirmAction)
        }
    };
    let cancel = button(text(if english { "Cancel" } else { "Cancelar" }).size(13))
        .padding([10, 16])
        .style(theme::secondary_button)
        .on_press(ManagerMessage::CancelConfirm);

    let card = container(
        column![
            text(title).size(18).color(theme::TEXT_PRIMARY),
            text(body).size(13).color(theme::TEXT_MUTED),
            row![Space::new().width(Length::Fill), cancel, confirm].spacing(8),
        ]
        .spacing(14),
    )
    .padding(20)
    .width(Length::Fixed(520.0))
    .style(theme::modal_card);

    centered_scroll(card.into())
}

fn centered_scroll<'a>(content: Element<'a, ManagerMessage>) -> Element<'a, ManagerMessage> {
    container(
        scrollable(
            container(content)
                .width(Length::Fill)
                .center_x(Length::Fill)
                .padding([16, 24]),
        )
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(theme::app_root)
    .into()
}
