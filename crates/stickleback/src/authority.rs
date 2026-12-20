use proofs::Digest;

pub trait CheckpointAuthority {
    fn authority_revision(&self) -> Digest;

    fn permits_checkpoint(&self, author: [u8; 32], named_revision: &Digest) -> bool;
}
