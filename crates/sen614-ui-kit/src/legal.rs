#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegalPage {
    About,
    AppLicense,
    Notice,
    ThirdParty,
    ThirdPartyFull,
    Terms,
    Disclaimer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentLanguage {
    Portuguese,
    English,
}

impl LegalPage {
    pub fn title(self) -> &'static str {
        match self {
            Self::About => "Sobre",
            Self::AppLicense => "Licença do aplicativo",
            Self::Notice => "Avisos de autoria",
            Self::ThirdParty | Self::ThirdPartyFull => "Licenças e créditos de terceiros",
            Self::Terms => "Termos de uso",
            Self::Disclaimer => "Aviso legal",
        }
    }

    pub fn content(self, language: DocumentLanguage) -> &'static str {
        let document = match self {
            Self::About => "",
            Self::AppLicense => include_str!("../../../LICENSE"),
            Self::Notice => include_str!("../../../NOTICE"),
            Self::ThirdParty => {
                return match language {
                    DocumentLanguage::Portuguese => {
                        "O Sen614 utiliza bibliotecas Rust de código aberto. As bibliotecas também incluem dependências próprias.\n\nIced — interface gráfica (MIT)\nSerde — serialização (MIT ou Apache-2.0)\nTOML — configurações (MIT ou Apache-2.0)\nthiserror — tratamento de erros (MIT ou Apache-2.0)\n\nFira Sans — fonte (SIL OFL 1.1)\nSynth Wave by Alex — música (CC0-1.0)\n\nOs ports instalados pelo Sen614 mantêm suas próprias licenças (PengVIn — GPL-3.0). Os avisos completos acompanham o aplicativo em THIRD_PARTY_LICENSES.txt e também podem ser consultados por páginas abaixo."
                    }
                    DocumentLanguage::English => {
                        "Sen614 uses open-source Rust libraries. These libraries also include dependencies of their own.\n\nIced — graphical interface (MIT)\nSerde — serialization (MIT or Apache-2.0)\nTOML — configuration (MIT or Apache-2.0)\nthiserror — error handling (MIT or Apache-2.0)\n\nFira Sans — font (SIL OFL 1.1)\nSynth Wave by Alex — music (CC0-1.0)\n\nPorts installed by Sen614 keep their own licenses (PengVIn — GPL-3.0). Complete notices accompany the application in THIRD_PARTY_LICENSES.txt and can also be read in pages below."
                    }
                };
            }
            Self::ThirdPartyFull => include_str!("../../../THIRD_PARTY_LICENSES.txt"),
            Self::Terms => include_str!("../../../TERMS_OF_USE.md"),
            Self::Disclaimer => include_str!("../../../DISCLAIMER.md"),
        };
        match document.split_once("\n<!-- ENGLISH -->\n") {
            Some((portuguese, english)) => match language {
                DocumentLanguage::Portuguese => portuguese,
                DocumentLanguage::English => english,
            },
            None => document,
        }
    }
}

pub const NOTICE_PAGE_BYTES: usize = 4096;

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

pub fn full_notice_pages() -> &'static [&'static str] {
    static PAGES: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    PAGES.get_or_init(|| split_notice(include_str!("../../../THIRD_PARTY_LICENSES.txt")))
}

#[derive(Debug, Clone, Copy)]
pub enum LegalLink {
    Apache,
    Music,
    Cc0,
}

impl LegalLink {
    pub fn url(self) -> &'static str {
        match self {
            Self::Apache => "https://www.apache.org/licenses/LICENSE-2.0",
            Self::Music => "https://opengameart.org/content/synth-wave-by-alex",
            Self::Cc0 => "https://creativecommons.org/publicdomain/zero/1.0/",
        }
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
            include_str!("../../../THIRD_PARTY_LICENSES.txt")
        );
        assert!(
            full_notice_pages()
                .iter()
                .all(|page| page.len() <= NOTICE_PAGE_BYTES)
        );
        for language in [DocumentLanguage::Portuguese, DocumentLanguage::English] {
            assert!(LegalPage::ThirdParty.content(language).len() < 2048);
        }
    }
}
