pub const SEGMENTATION_PROFILE: &str = genet_text::PROFILE;

pub const TOKENIZER_NAME: &str = "unicode-words";

pub type Stemmer = fn(&str) -> String;

#[derive(Clone, Copy, Debug, Default)]
pub struct Tokenizer {
    pub stem: Option<Stemmer>,
}

impl Tokenizer {
    pub const fn new() -> Self {
        Self { stem: None }
    }

    pub const fn with_stemmer(stem: Stemmer) -> Self {
        Self { stem: Some(stem) }
    }

    fn segment(text: &str) -> impl Iterator<Item = &str> {
        genet_text::words(text)
    }

    pub fn tokens(&self, text: &str) -> Vec<String> {
        let mut out = Vec::new();
        self.tokens_into(text, &mut out);
        out
    }

    pub fn tokens_into(&self, text: &str, out: &mut Vec<String>) {
        for word in Self::segment(text) {
            for piece in word.split(|c: char| !c.is_alphanumeric()) {
                if piece.is_empty() {
                    continue;
                }
                let lowered = if piece.is_ascii() {
                    piece.to_ascii_lowercase()
                } else {
                    piece.to_lowercase()
                };
                out.push(match self.stem {
                    Some(stem) => stem(&lowered),
                    None => lowered,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_and_titles_tokenize_into_lowercase_components() {
        let tokenizer = Tokenizer::new();
        assert_eq!(
            tokenizer.tokens("https://docs.example/rust/async/book/getting-started"),
            [
                "https", "docs", "example", "rust", "async", "book", "getting", "started"
            ]
        );
        assert_eq!(
            tokenizer.tokens("Vello Scene Encoding API"),
            ["vello", "scene", "encoding", "api"]
        );
        assert!(tokenizer.tokens("  ---  ").is_empty());
    }

    #[test]
    fn shared_boundaries_keep_the_existing_index_token_stream() {
        assert_eq!(
            Tokenizer::new().tokens("don't 3.14 foo_bar café"),
            ["don", "t", "3", "14", "foo", "bar", "café"]
        );
        assert_eq!(TOKENIZER_NAME, "unicode-words");
        assert_eq!(SEGMENTATION_PROFILE, "uax29-default-unicode-17.0.0");
    }

    #[test]
    fn the_stemmer_seam_is_a_no_op_until_installed() {
        assert_eq!(Tokenizer::new().tokens("Running"), ["running"]);
        fn chop(word: &str) -> String {
            word.trim_end_matches("ing").to_string()
        }
        assert_eq!(Tokenizer::with_stemmer(chop).tokens("Running"), ["runn"]);
    }

    #[test]
    fn segmentation_is_not_ascii_only() {
        let tokenizer = Tokenizer::new();
        assert_eq!(tokenizer.tokens("Grüße, Welt"), ["grüße", "welt"]);
        assert_eq!(tokenizer.tokens("東京 tower"), ["東", "京", "tower"]);
    }
}
