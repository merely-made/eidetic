use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HashFn {
    Blake3,
    Sha256,
}

impl HashFn {
    pub const fn multicodec(self) -> u64 {
        match self {
            HashFn::Blake3 => 0x1e,
            HashFn::Sha256 => 0x12,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            HashFn::Blake3 => "blake3",
            HashFn::Sha256 => "sha2-256",
        }
    }

    /// The algorithm identifier the OCI image specification registers.
    pub const fn oci_name(self) -> &'static str {
        match self {
            HashFn::Blake3 => "blake3",
            HashFn::Sha256 => "sha256",
        }
    }

    pub const fn digest_len(self) -> usize {
        match self {
            HashFn::Blake3 | HashFn::Sha256 => 32,
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        match name {
            "blake3" => Some(HashFn::Blake3),
            "sha256" | "sha2-256" => Some(HashFn::Sha256),
            _ => None,
        }
    }

    fn from_multicodec(code: u64) -> Option<Self> {
        match code {
            0x1e => Some(HashFn::Blake3),
            0x12 => Some(HashFn::Sha256),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HashError {
    UnknownFunction,
    BadLength,
    BadHex,
    Truncated,
}

impl std::fmt::Display for HashError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            HashError::UnknownFunction => "unknown hash function",
            HashError::BadLength => "digest length mismatch",
            HashError::BadHex => "invalid hex in digest",
            HashError::Truncated => "truncated multihash",
        })
    }
}

impl std::error::Error for HashError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Hash {
    func: HashFn,
    digest: [u8; 32],
}

impl Hash {
    pub fn of(bytes: &[u8]) -> Self {
        Self {
            func: HashFn::Blake3,
            digest: *blake3::hash(bytes).as_bytes(),
        }
    }

    pub fn digest(func: HashFn, bytes: &[u8]) -> Self {
        let digest = match func {
            HashFn::Blake3 => *blake3::hash(bytes).as_bytes(),
            HashFn::Sha256 => {
                use sha2::Digest as _;
                sha2::Sha256::digest(bytes).into()
            }
        };
        Self { func, digest }
    }

    pub const fn from_digest(func: HashFn, digest: [u8; 32]) -> Self {
        Self { func, digest }
    }

    pub fn sha256(bytes: &[u8]) -> Self {
        Self::digest(HashFn::Sha256, bytes)
    }

    /// Whether `bytes` hash to this digest under the function it names.
    pub fn matches(&self, bytes: &[u8]) -> bool {
        Self::digest(self.func, bytes) == *self
    }

    /// The OCI digest string, `sha256:<hex>`, which registries and `wkg.lock` use.
    pub fn to_oci(&self) -> String {
        format!("{}:{}", self.func.oci_name(), self.to_hex())
    }

    pub fn from_chunks<'a, I: IntoIterator<Item = &'a [u8]>>(chunks: I) -> Self {
        let mut hasher = blake3::Hasher::new();
        for chunk in chunks {
            hasher.update(chunk);
        }
        Self {
            func: HashFn::Blake3,
            digest: *hasher.finalize().as_bytes(),
        }
    }

    pub fn from_reader<R: std::io::Read>(mut reader: R) -> std::io::Result<Self> {
        let mut hasher = blake3::Hasher::new();
        let mut buffer = [0u8; 65_536];
        loop {
            let n = reader.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            hasher.update(&buffer[..n]);
        }
        Ok(Self {
            func: HashFn::Blake3,
            digest: *hasher.finalize().as_bytes(),
        })
    }

    pub fn func(&self) -> HashFn {
        self.func
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.digest
    }

    pub fn to_hex(&self) -> String {
        let mut out = String::with_capacity(self.digest.len() * 2);
        for byte in &self.digest {
            out.push_str(&format!("{byte:02x}"));
        }
        out
    }

    pub fn to_multihash_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(2 + self.digest.len());
        write_uvarint(self.func.multicodec(), &mut out);
        write_uvarint(self.func.digest_len() as u64, &mut out);
        out.extend_from_slice(&self.digest);
        out
    }

    pub fn from_multihash_bytes(bytes: &[u8]) -> Result<Self, HashError> {
        let (code, n1) = read_uvarint(bytes).ok_or(HashError::Truncated)?;
        let func = HashFn::from_multicodec(code).ok_or(HashError::UnknownFunction)?;
        let rest = &bytes[n1..];
        let (len, n2) = read_uvarint(rest).ok_or(HashError::Truncated)?;
        let digest_bytes = &rest[n2..];
        if len as usize != func.digest_len() || digest_bytes.len() != func.digest_len() {
            return Err(HashError::BadLength);
        }
        let mut digest = [0u8; 32];
        digest.copy_from_slice(digest_bytes);
        Ok(Self { func, digest })
    }

    pub fn parse(s: &str) -> Result<Self, HashError> {
        let (name, hex) = match s.split_once(':') {
            Some((name, hex)) => (name, hex),
            None => ("blake3", s),
        };
        let func = HashFn::from_name(name).ok_or(HashError::UnknownFunction)?;
        if hex.len() != func.digest_len() * 2 {
            return Err(HashError::BadLength);
        }
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(HashError::BadHex);
        }
        let mut digest = [0u8; 32];
        for (idx, pair) in hex.as_bytes().chunks(2).enumerate() {
            let byte_str = std::str::from_utf8(pair).map_err(|_| HashError::BadHex)?;
            digest[idx] = u8::from_str_radix(byte_str, 16).map_err(|_| HashError::BadHex)?;
        }
        Ok(Self { func, digest })
    }
}

impl std::fmt::Display for Hash {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}:{}", self.func.name(), self.to_hex())
    }
}

impl Serialize for Hash {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Hash {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Hash::parse(&s).map_err(serde::de::Error::custom)
    }
}

fn write_uvarint(mut value: u64, out: &mut Vec<u8>) {
    loop {
        let mut byte = (value & 0x7f) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if value == 0 {
            break;
        }
    }
}

fn read_uvarint(bytes: &[u8]) -> Option<(u64, usize)> {
    let mut value = 0u64;
    let mut shift = 0u32;
    for (idx, &byte) in bytes.iter().enumerate() {
        if shift >= 64 {
            return None;
        }
        value |= ((byte & 0x7f) as u64) << shift;
        if byte & 0x80 == 0 {
            return Some((value, idx + 1));
        }
        shift += 7;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn sha256_reads_and_writes_the_registry_form() {
        let hash = Hash::sha256(b"abc");
        assert_eq!(hash.to_oci(), format!("sha256:{ABC}"));
        assert_eq!(Hash::parse(&hash.to_oci()), Ok(hash));
        assert_eq!(Hash::parse(&hash.to_string()), Ok(hash));
        assert!(hash.matches(b"abc"));
        assert!(!hash.matches(b"abd"));
    }

    #[test]
    fn a_bare_digest_is_blake3() {
        let hash = Hash::of(b"abc");
        assert_eq!(Hash::parse(&hash.to_hex()), Ok(hash));
        assert!(hash.matches(b"abc"));
        assert_eq!(Hash::parse(ABC).map(|h| h.matches(b"abc")), Ok(false));
    }

    #[test]
    fn malformed_text_is_refused() {
        assert_eq!(Hash::parse("md5:00"), Err(HashError::UnknownFunction));
        assert_eq!(Hash::parse("sha256:00"), Err(HashError::BadLength));
        assert_eq!(Hash::parse(&"é".repeat(32)), Err(HashError::BadHex));
        assert_eq!(Hash::parse(&"+f".repeat(32)), Err(HashError::BadHex));
    }
}
