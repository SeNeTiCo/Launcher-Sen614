use super::{App, Message, theme};
use crate::i18n::Language;
use iced::{
    Alignment, Element, Length,
    widget::{Space, button, column, container, row, scrollable, text},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LegalPage {
    About,
    AppLicense,
    Notice,
    ThirdParty,
    ThirdPartyFull,
    Terms,
    Disclaimer,
}

impl LegalPage {
    fn title(self) -> &'static str {
        match self {
            Self::About => "Sobre",
            Self::AppLicense => "Licença do aplicativo",
            Self::Notice => "Avisos de autoria",
            Self::ThirdParty | Self::ThirdPartyFull => "Licenças e créditos de terceiros",
            Self::Terms => "Termos de uso",
            Self::Disclaimer => "Aviso legal",
        }
    }

    fn content(self, language: Language) -> &'static str {
        let document = match self {
            Self::About => "",
            Self::AppLicense => include_str!("../../LICENSE"),
            Self::Notice => include_str!("../../NOTICE"),
            Self::ThirdParty => {
                return match language {
                    Language::Portuguese => {
                        "O Sen614 utiliza bibliotecas Rust de código aberto. As bibliotecas também incluem dependências próprias.\n\nIced — interface gráfica (MIT)\nSerde — serialização (MIT ou Apache-2.0)\nTOML — configurações (MIT ou Apache-2.0)\nthiserror — tratamento de erros (MIT ou Apache-2.0)\nquick-xml — leitura de XML (MIT)\n\nFira Sans — fonte (SIL OFL 1.1)\nVIctory-xmem — presets de configuração (GPL-3.0-or-later)\nSynth Wave by Alex — música (CC0-1.0)\n\nOs avisos completos acompanham o aplicativo em THIRD_PARTY_LICENSES.txt e também podem ser consultados por páginas abaixo."
                    }
                    Language::English => {
                        "Sen614 uses open-source Rust libraries. These libraries also include dependencies of their own.\n\nIced — graphical interface (MIT)\nSerde — serialization (MIT or Apache-2.0)\nTOML — configuration (MIT or Apache-2.0)\nthiserror — error handling (MIT or Apache-2.0)\nquick-xml — XML parsing (MIT)\n\nFira Sans — font (SIL OFL 1.1)\nVIctory-xmem — configuration presets (GPL-3.0-or-later)\nSynth Wave by Alex — music (CC0-1.0)\n\nComplete notices accompany the application in THIRD_PARTY_LICENSES.txt and can also be read in pages below."
                    }
                };
            }
            Self::ThirdPartyFull => include_str!("../../THIRD_PARTY_LICENSES.txt"),
            Self::Terms => include_str!("../../TERMS_OF_USE.md"),
            Self::Disclaimer => include_str!("../../DISCLAIMER.md"),
        };
        match document.split_once("\n<!-- ENGLISH -->\n") {
            Some((portuguese, english)) => match language {
                Language::Portuguese => portuguese,
                Language::English => english,
            },
            None => document,
        }
    }
}

const NOTICE_PAGE_BYTES: usize = 4096;

fn split_notice(document: &str) -> Vec<&str> {
    let mut pages = Vec::new();
    let mut remaining = document;
    while !remaining.is_empty() {
        let mut end = remaining.len().min(NOTICE_PAGE_BYTES);
        while !remaining.is_char_boundary(end) {
            end -= 1;
        }
        if end < remaining.len()
            && let Some(newline) = remaining[..end].rfind('\n')
        {
            end = newline + 1;
        }
        pages.push(&remaining[..end]);
        remaining = &remaining[end..];
    }
    pages
}

pub(super) fn full_notice_pages() -> &'static [&'static str] {
    static PAGES: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    PAGES.get_or_init(|| split_notice(include_str!("../../THIRD_PARTY_LICENSES.txt")))
}

#[derive(Debug, Clone, Copy)]
pub(super) enum LegalLink {
    Apache,
    Music,
    Cc0,
}

impl LegalLink {
    pub(super) fn url(self) -> &'static str {
        match self {
            Self::Apache => "https://www.apache.org/licenses/LICENSE-2.0",
            Self::Music => "https://opengameart.org/content/synth-wave-by-alex",
            Self::Cc0 => "https://creativecommons.org/publicdomain/zero/1.0/",
        }
    }
}

impl App {
    pub(super) fn view_legal(&self, page: LegalPage) -> Element<'_, Message> {
        let navigate = |label, page| {
            button(self.localized_text(label).size(13))
                .padding([9, 14])
                .style(theme::secondary_button)
                .on_press(Message::LegalPage(Some(page)))
        };
        let link = |label, target| {
            button(self.localized_text(label).size(13))
                .padding([9, 14])
                .style(theme::secondary_button)
                .on_press(Message::LegalLink(target))
        };
        let body: Element<'_, Message> = if page == LegalPage::About {
            column![
                self.localized_text("Sen614").size(32),
                self.localized_text("Launcher independente de código aberto")
                    .size(14).color(theme::TEXT_MUTED),
                self.localized_text("Licença do aplicativo").size(18),
                self.localized_text("Apache License 2.0 (Apache-2.0)").size(14),
                self.localized_text("Aplicável ao código original do Sen614. Componentes de terceiros mantêm suas próprias licenças.")
                    .size(13).color(theme::TEXT_MUTED),
                row![
                    navigate("Consultar licença", LegalPage::AppLicense),
                    link("Página oficial da Apache 2.0", LegalLink::Apache),
                ].spacing(10),
                self.localized_text("Créditos musicais").size(18),
                self.localized_text("Synth Wave by Alex").size(15),
                self.localized_text("Artista • Alex McCulloch (Pro Sensory)").size(13),
                self.localized_text("Licença • CC0 1.0 Universal (CC0-1.0)").size(13),
                row![
                    link("Página original da música", LegalLink::Music),
                    link("Consultar CC0 1.0", LegalLink::Cc0),
                ].spacing(10),
                self.localized_text("Componentes de terceiros").size(18),
                self.localized_text("Inclui dependências Rust, fontes e presets de configuração do VIctory-xmem, preservados sob suas licenças de origem.")
                    .size(13).color(theme::TEXT_MUTED),
                navigate("Licenças e créditos de terceiros", LegalPage::ThirdParty),
                self.localized_text("Informações legais").size(18),
                row![
                    navigate("Termos de uso", LegalPage::Terms),
                    navigate("Aviso legal", LegalPage::Disclaimer),
                    navigate("Avisos de autoria", LegalPage::Notice),
                ].spacing(10),
                self.localized_text("Copyright © 2026 — Sen614")
                    .size(12).color(theme::TEXT_MUTED),
            ].spacing(14).into()
        } else {
            let mut document = column![];
            if page == LegalPage::AppLicense {
                document = document.push(
                    self.localized_text("O texto oficial da Apache 2.0 é apresentado em inglês.")
                        .size(13)
                        .color(theme::TEXT_MUTED),
                );
            }
            let content = if page == LegalPage::ThirdPartyFull {
                let pages = full_notice_pages();
                pages[self.legal_text_page.min(pages.len() - 1)]
            } else {
                page.content(self.config.language)
            };
            document = document.push(text(content).size(13));
            if page == LegalPage::ThirdParty {
                document =
                    document.push(navigate("Ler avisos completos", LegalPage::ThirdPartyFull));
            }
            document.spacing(12).into()
        };
        let back = if page == LegalPage::About {
            None
        } else if page == LegalPage::ThirdPartyFull {
            Some(LegalPage::ThirdParty)
        } else {
            Some(LegalPage::About)
        };
        let header = row![
            self.localized_text(page.title()).size(22),
            Space::new().width(Length::Fill),
            button(self.localized_text("Voltar").size(13))
                .padding([9, 14])
                .style(theme::purple_button)
                .on_press(Message::LegalPage(back)),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        let mut layout = column![header].spacing(20);
        if page == LegalPage::ThirdPartyFull {
            let count = full_notice_pages().len();
            let current = self.legal_text_page.min(count - 1);
            let previous = button(self.localized_text("Anterior"))
                .padding([8, 14])
                .style(theme::secondary_button)
                .on_press_maybe(current.checked_sub(1).map(Message::LegalTextPage));
            let next = button(self.localized_text("Próxima"))
                .padding([8, 14])
                .style(theme::secondary_button)
                .on_press_maybe(
                    (current + 1 < count).then_some(Message::LegalTextPage(current + 1)),
                );
            layout = layout.push(
                row![
                    previous,
                    self.localized_text(format!("Página {} de {}", current + 1, count))
                        .size(13),
                    next,
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            );
        }
        layout = layout.push(
            scrollable(body)
                .id("legal-document")
                .height(Length::Fill)
                .width(Length::Fill),
        );
        container(
            container(layout)
                .padding(24)
                .max_width(880)
                .height(Length::Fill)
                .style(theme::card),
        )
        .padding(iced::Padding {
            bottom: 80.0,
            ..iced::Padding::new(20.0)
        })
        .center_x(Length::Fill)
        .height(Length::Fill)
        .style(theme::app_root)
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notices_are_bounded_and_preserved_across_unicode_page_boundaries() {
        let input = format!("{}\n{}", "á🙂".repeat(4000), "linha\n".repeat(4000));
        let pages = split_notice(&input);
        assert!(pages.len() > 1);
        assert!(
            pages
                .iter()
                .all(|page| !page.is_empty() && page.len() <= NOTICE_PAGE_BYTES)
        );
        assert_eq!(pages.concat(), input);
        assert_eq!(
            full_notice_pages().concat(),
            include_str!("../../THIRD_PARTY_LICENSES.txt")
        );
        assert!(
            full_notice_pages()
                .iter()
                .all(|page| page.len() <= NOTICE_PAGE_BYTES)
        );
        for language in Language::ALL {
            assert!(LegalPage::ThirdParty.content(language).len() < 2048);
        }
    }

    #[test]
    fn legal_navigation_keeps_setup_state_and_documents_work_in_both_languages() {
        let mut app = App {
            first_run: true,
            settings_open: true,
            ..App::default()
        };
        for language in Language::ALL {
            app.config.language = language;
            for page in [
                LegalPage::About,
                LegalPage::AppLicense,
                LegalPage::Notice,
                LegalPage::ThirdParty,
                LegalPage::ThirdPartyFull,
                LegalPage::Terms,
                LegalPage::Disclaimer,
            ] {
                let _ = app.update(Message::LegalPage(Some(page)));
                assert_eq!(app.legal_page, Some(page));
                let _ = app.view();
                if page != LegalPage::About {
                    assert!(!page.content(language).is_empty());
                }
            }
        }
        let _ = app.update(Message::LegalPage(Some(LegalPage::ThirdPartyFull)));
        let _ = app.update(Message::LegalTextPage(usize::MAX));
        assert_eq!(app.legal_text_page, full_notice_pages().len() - 1);
        let _ = app.view();
        let _ = app.update(Message::LegalPage(Some(LegalPage::ThirdParty)));
        assert_eq!(app.legal_text_page, 0);
        let _ = app.update(Message::LegalPage(None));
        assert!(app.legal_page.is_none());
        assert!(app.first_run);
        assert!(app.settings_open);
        assert!(
            LegalPage::Notice
                .content(Language::Portuguese)
                .contains("Artista")
        );
        assert!(
            LegalPage::Notice
                .content(Language::English)
                .contains("Artist")
        );
        assert!(
            !LegalPage::Terms
                .content(Language::English)
                .contains("Termos de uso")
        );
        assert!(
            LegalPage::AppLicense
                .content(Language::English)
                .contains("Version 2.0, January 2004")
        );
    }
}
