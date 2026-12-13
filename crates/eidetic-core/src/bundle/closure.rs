// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use super::Bundle;
use crate::{
    BlobFetcher, BlobManifest, Error, ManifestId, PayloadSealer, Result, Store, TypedPayload,
};
use std::collections::{HashMap, HashSet};

/// Limits count the root and all examined references, even unsuccessful ones.
/// `max_bytes` bounds cumulative declared cleartext; a fetcher must enforce
/// its own download limit before materializing remote bodies.
#[derive(Clone, Copy, Debug)]
pub struct BundleLimits {
    pub max_depth: usize,
    pub max_members: usize,
    pub max_bytes: u64,
}

impl Default for BundleLimits {
    fn default() -> Self {
        Self {
            max_depth: 32,
            max_members: 4096,
            max_bytes: 256 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Debug)]
pub struct VerifiedMember {
    pub manifest: BlobManifest,
    pub bytes: Vec<u8>,
}

/// Authenticated closure in root-first discovery order. An optional subtree
/// that is unavailable is excluded in full; repeated members appear once.
#[derive(Debug)]
pub struct BundleClosure {
    pub root: ManifestId,
    pub members: Vec<VerifiedMember>,
    pub omitted_optional: Vec<ManifestId>,
}

struct Checked {
    member: VerifiedMember,
    children: Vec<ManifestId>,
    omitted: Vec<ManifestId>,
    height: usize,
}

enum WalkError {
    Unavailable(Error),
    Invalid(Error),
}

impl WalkError {
    fn into_error(self) -> Error {
        match self {
            Self::Unavailable(error) | Self::Invalid(error) => error,
        }
    }
}

struct Walk<'a> {
    store: &'a mut dyn Store,
    fetcher: &'a mut dyn BlobFetcher,
    sealer: Option<&'a dyn PayloadSealer>,
    authorize: &'a dyn Fn(&BlobManifest) -> Result<()>,
    limits: BundleLimits,
    seen: HashMap<ManifestId, Checked>,
    active: HashSet<ManifestId>,
    refs: usize,
    bytes: u64,
}

impl Walk<'_> {
    async fn visit(
        &mut self,
        id: ManifestId,
        depth: usize,
    ) -> std::result::Result<usize, WalkError> {
        self.refs = self.refs.saturating_add(1);
        if depth > self.limits.max_depth || self.refs > self.limits.max_members {
            return Err(WalkError::Invalid(Error::new(
                "Bundle depth or reference limit exceeded",
            )));
        }
        if let Some(seen) = self.seen.get(&id) {
            if depth.saturating_add(seen.height) > self.limits.max_depth {
                return Err(WalkError::Invalid(Error::new(
                    "Bundle depth limit exceeded",
                )));
            }
            return Ok(seen.height);
        }
        if !self.active.insert(id) {
            return Err(WalkError::Invalid(Error::new(format!(
                "Bundle cycle at {id}"
            ))));
        }
        let result = self.check(id, depth).await;
        self.active.remove(&id);
        let checked = result?;
        let height = checked.height;
        self.seen.insert(id, checked);
        Ok(height)
    }

    async fn check(
        &mut self,
        id: ManifestId,
        depth: usize,
    ) -> std::result::Result<Checked, WalkError> {
        let manifest = crate::manifest::load_manifest(self.store, id)
            .await
            .map_err(WalkError::Invalid)?
            .ok_or_else(|| {
                WalkError::Unavailable(Error::new(format!("Bundle manifest {id} is missing")))
            })?;
        (self.authorize)(&manifest).map_err(WalkError::Unavailable)?;
        self.bytes = self
            .bytes
            .checked_add(manifest.byte_size)
            .filter(|size| *size <= self.limits.max_bytes)
            .ok_or_else(|| WalkError::Invalid(Error::new("Bundle byte limit exceeded")))?;
        let bytes = crate::resolve_sealed_blob(self.store, self.fetcher, self.sealer, &manifest)
            .await
            .map_err(WalkError::Unavailable)?;
        let mut checked = Checked {
            member: VerifiedMember { manifest, bytes },
            children: Vec::new(),
            omitted: Vec::new(),
            height: 0,
        };
        if Bundle::schema_ref() == checked.member.manifest.schema {
            let bundle = Bundle::deserialize_from_bytes(&checked.member.bytes)
                .map_err(WalkError::Invalid)?;
            for member in bundle.members {
                match Box::pin(self.visit(member.manifest, depth + 1)).await {
                    Ok(height) => {
                        checked.children.push(member.manifest);
                        checked.height = checked.height.max(height + 1);
                    }
                    Err(WalkError::Unavailable(_)) if !member.required => {
                        checked.omitted.push(member.manifest)
                    }
                    Err(error) => return Err(error),
                }
            }
        }
        Ok(checked)
    }
}

/// Verify a bundle and all of its required parts with version-aware, seal-aware
/// reads. The caller must authorize the root and each distinct member under the
/// current grant, and may reject schemas its profile does not recognize. Pass
/// [`crate::NoFetcher`] to require reconstruction without an origin service.
pub async fn verify_bundle_closure(
    store: &mut dyn Store,
    fetcher: &mut dyn BlobFetcher,
    sealer: Option<&dyn PayloadSealer>,
    root: ManifestId,
    limits: BundleLimits,
    authorize: &dyn Fn(&BlobManifest) -> Result<()>,
) -> Result<BundleClosure> {
    let mut walk = Walk {
        store,
        fetcher,
        sealer,
        authorize,
        limits,
        seen: HashMap::new(),
        active: HashSet::new(),
        refs: 0,
        bytes: 0,
    };
    walk.visit(root, 0).await.map_err(WalkError::into_error)?;
    if walk.seen[&root].member.manifest.schema != Bundle::schema_ref() {
        return Err(Error::new("Closure root is not a Bundle"));
    }
    let mut closure = BundleClosure {
        root,
        members: Vec::new(),
        omitted_optional: Vec::new(),
    };
    let mut work = vec![root];
    let mut omitted = HashSet::new();
    while let Some(id) = work.pop() {
        if let Some(checked) = walk.seen.remove(&id) {
            closure.members.push(checked.member);
            work.extend(checked.children.into_iter().rev());
            for id in checked.omitted {
                if omitted.insert(id) {
                    closure.omitted_optional.push(id);
                }
            }
        }
    }
    Ok(closure)
}

// A real back-edge would require a self-referential content hash. Enter at
// the recursive boundary so this tests cycle rejection, not a bad digest.
#[test]
fn active_ancestor_is_a_cycle_even_before_fetch() {
    let root = ManifestId::of_blob(b"active root");
    let mut walk = Walk {
        store: &mut crate::MemoryBackend::default(),
        fetcher: &mut crate::NoFetcher,
        sealer: None,
        authorize: &|_| Ok(()),
        limits: BundleLimits::default(),
        seen: HashMap::new(),
        active: HashSet::from([root]),
        refs: 1,
        bytes: 0,
    };
    match pollster::block_on(walk.visit(root, 1)) {
        Err(WalkError::Invalid(error)) => assert!(error.to_string().contains("Bundle cycle")),
        _ => panic!("required ancestor edge did not fail as a cycle"),
    }
}
