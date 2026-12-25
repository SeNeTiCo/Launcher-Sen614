use super::{App, Message};
use crate::i18n::Language;
use iced::{
    Alignment, Element, Length,
    widget::{Space, button, column, container, row, scrollable, text},
};
pub(super) use sen614_ui_kit::legal::{LegalLink, LegalPage, full_notice_pages};
use sen614_ui_kit::{legal::DocumentLanguage, theme};

fn document_language(language: Language) -> DocumentLanguage {
    match language {
        Language::Portuguese => DocumentLanguage::Portuguese,
        Language::English => DocumentLanguage::English,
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
                sen614_ui_kit::app_icon(72.0),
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
                self.localized_text("Inclui dependências Rust e fontes. Os ports (PengVIn, VODKA e futuros) são baixados e executados pelos projetos originais, preservados sob suas próprias licenças.")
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
                page.content(document_language(self.config.language))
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
    fn legal_navigation_keeps_state_and_documents_work_in_both_languages() {
        let mut app = App::default();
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
                    assert!(!page.content(document_language(language)).is_empty());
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
        assert!(
            LegalPage::Notice
                .content(document_language(Language::Portuguese))
                .contains("Artista")
        );
        assert!(
            LegalPage::Notice
                .content(document_language(Language::English))
                .contains("Artist")
        );
        assert!(
            !LegalPage::Terms
                .content(document_language(Language::English))
                .contains("Termos de uso")
        );
        assert!(
            LegalPage::AppLicense
                .content(document_language(Language::English))
                .contains("Version 2.0, January 2004")
        );
    }
}
