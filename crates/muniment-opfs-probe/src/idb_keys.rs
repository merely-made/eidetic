#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonAsciiKey {
    pub what: &'static str,
    pub key: String,
}

impl std::fmt::Display for NonAsciiKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}: {:?} is not ASCII. This range backend declares an ASCII key contract because \
             IndexedDB orders by UTF-16 code unit while muniment::Backend::scan is specified in \
             Rust's code-point order; the two disagree outside the BMP, so a range query cannot \
             honour the contract for such keys",
            self.what, self.key
        )
    }
}

pub fn require_ascii(what: &'static str, key: &str) -> Result<(), NonAsciiKey> {
    if key.is_ascii() {
        Ok(())
    } else {
        Err(NonAsciiKey {
            what,
            key: key.to_string(),
        })
    }
}

pub fn ascii_prefix_upper_bound(prefix: &str) -> Option<String> {
    let mut bytes = prefix.as_bytes().to_vec();
    while let Some(last) = bytes.pop() {
        if last < 0x7F {
            bytes.push(last + 1);
            return Some(String::from_utf8(bytes).expect("ASCII in, ASCII out"));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_bound_is_the_immediate_successor() {
        assert_eq!(ascii_prefix_upper_bound("log/").as_deref(), Some("log0"));
        assert_eq!(ascii_prefix_upper_bound("a").as_deref(), Some("b"));
        assert_eq!(ascii_prefix_upper_bound("blob/").as_deref(), Some("blob0"));
    }

    #[test]
    fn bound_admits_every_ascii_continuation_and_excludes_the_next_prefix() {
        for prefix in ["log/", "a", "blob/", "op", "~"] {
            let bound = ascii_prefix_upper_bound(prefix).expect("has a successor");
            for suffix in ["", "\x00", "0", "z", "\x7F", "\x7F\x7F", "zzzzzzzz"] {
                let key = format!("{prefix}{suffix}");
                assert!(
                    key.as_str() >= prefix && key.as_str() < bound.as_str(),
                    "{key:?} must lie in [{prefix:?}, {bound:?})"
                );
            }
            assert!(!bound.starts_with(prefix));
        }
    }

    #[test]
    fn carrying_past_del_drops_to_the_previous_byte() {
        assert_eq!(ascii_prefix_upper_bound("a\x7F").as_deref(), Some("b"));
        assert_eq!(ascii_prefix_upper_bound("a\x7F\x7F").as_deref(), Some("b"));
        assert_eq!(ascii_prefix_upper_bound(""), None);
        assert_eq!(ascii_prefix_upper_bound("\x7F"), None);
        assert_eq!(ascii_prefix_upper_bound("\x7F\x7F"), None);
    }

    #[test]
    fn the_contract_refuses_what_it_cannot_order() {
        assert!(require_ascii("scan start", "log/0001").is_ok());
        assert!(require_ascii("scan start", "log/é").is_err());
        assert!(require_ascii("list prefix", "\u{FFFF}").is_err());
        assert!(require_ascii("list prefix", "\u{10000}").is_err());
    }

    #[test]
    fn rust_and_utf16_orders_disagree_outside_the_bmp() {
        let bmp = "\u{FFFF}";
        let supplementary = "\u{10000}";
        assert!(bmp < supplementary, "Rust orders by code point");

        let utf16 = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
        assert!(
            utf16(bmp) > utf16(supplementary),
            "UTF-16 code-unit order, which IndexedDB uses, puts U+FFFF above a surrogate pair"
        );
        assert!(require_ascii("key", bmp).is_err());
        assert!(require_ascii("key", supplementary).is_err());
    }
}
