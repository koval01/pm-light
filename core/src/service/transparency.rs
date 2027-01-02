//! Asking Proton for the proof that everyone is shown the same keys of a person, and holding it against its tree.
//!
//! Sending and reading do not ask yet: only `app/examples/live_check.rs` does.

use super::{Deserialize, Error, Result, Service, encoded, now_seconds, on_worker};
use crate::{
    crypto::theirs::{Purpose, Signed, signed_lists},
    transparency::{Epoch, Fault, Needed, Proof, Root, Verdict, logs::Logs, name, needed},
};

/// How long the newest tree is kept, in seconds, as in Proton's web client. A new one is made about every four hours.
const KEPT: u64 = 2 * 60 * 60;
/// Proton's answer about a tree too old to be asked about.
const TREE_TOO_OLD: u16 = 422;

/// The newest tree Proton showed, its root proven public.
#[derive(Clone, Copy)]
pub(super) struct Tree {
    id: u32,
    root: Root,
    /// When it was read, in seconds since 1970.
    read: u64,
}

/// Why a check ended early: something in it does not hold, or there was nothing to judge by.
#[derive(Debug)]
enum Halt {
    Fault(Fault),
    Unknown(Error),
}

impl From<Fault> for Halt {
    fn from(fault: Fault) -> Self {
        match fault {
            // It says that this version of the app is old, and nothing of the keys.
            Fault::OldLogs => Self::Unknown(Error::other(fault.to_string())),
            _ => Self::Fault(fault),
        }
    }
}

impl From<Error> for Halt {
    fn from(error: Error) -> Self {
        Self::Unknown(error)
    }
}

impl Service {
    /// What the tree says of the keys a letter to this person would be encrypted to. Nothing for someone elsewhere, and
    /// an error when it could not be found out, which speaks neither for the keys nor against them.
    pub async fn standing_of(&self, email: &str) -> Result<Option<Verdict>> {
        let Some(answer) = self.named_keys(email).await? else { return Ok(None) };
        let lists = on_worker(move || signed_lists(answer, Purpose::Encrypting)).await?;
        let mut standing = Verdict::Unproven;
        for signed in &lists {
            match self.hold(signed, email).await {
                Ok(verdict) if signed.counts => standing = verdict,
                Ok(_) => {}
                Err(Halt::Fault(fault)) => return Ok(Some(Verdict::Failed(fault))),
                Err(Halt::Unknown(error)) => return Err(error),
            }
        }
        Ok(Some(standing))
    }

    async fn hold(&self, signed: &Signed, email: &str) -> std::result::Result<Verdict, Halt> {
        let needed = needed(signed)?;
        let (revision, next, since) = match needed {
            Needed::Later(verdict) => return Ok(verdict),
            Needed::Nothing => (1, None, 0),
            Needed::Place { revision, next, claim, .. } => (revision, Some(next), claim.since()),
        };
        let name = if signed.of_domain { name::of_domain(email) } else { name::of_address(email) };
        let mut tree = self.tree(since).await?;
        let (proof, after) = match self.proofs(tree.id, &name, revision, next).await {
            Err(Error::Api { status: TREE_TOO_OLD, .. }) => {
                tree = self.tree(tree.id.saturating_add(1)).await?;
                self.proofs(tree.id, &name, revision, next).await?
            }
            answered => answered?,
        };
        Ok(needed.prove(&tree.root, &name, &proof, after.as_ref())?)
    }

    /// The proofs for a list and for the one that would come after it, from one tree.
    async fn proofs(&self, tree: u32, name: &str, revision: u32, next: Option<u32>) -> Result<(Proof, Option<Proof>)> {
        let after = async {
            match next {
                Some(next) => self.proof(tree, name, next).await.map(Some),
                None => Ok(None),
            }
        };
        futures::future::try_join(self.proof(tree, name, revision), after).await
    }

    async fn proof(&self, tree: u32, name: &str, revision: u32) -> Result<Proof> {
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct Reply {
            proof: Proof,
        }
        let path = format!("/kt/v1/epochs/{tree}/proof?Identifier={}&Revision={revision}", encoded(name));
        Ok(self.client.get::<Reply>(&path).await?.proof)
    }

    /// The newest tree, of epoch `least` or a later one: an older tree cannot show a list that came after it, and a
    /// proof from it would make true keys look false.
    async fn tree(&self, least: u32) -> std::result::Result<Tree, Halt> {
        let now = now_seconds();
        let mut kept = self.tree.lock().await;
        if let Some(tree) = *kept
            && tree.id >= least
            && now.abs_diff(tree.read) < KEPT
        {
            return Ok(tree);
        }
        let tree = self.newest_tree(least, now, Logs::built_in()).await?;
        *kept = Some(tree);
        drop(kept);
        Ok(tree)
    }

    async fn newest_tree(&self, least: u32, now: u64, logs: &Logs) -> std::result::Result<Tree, Halt> {
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct Reply {
            epochs: Vec<Epoch>,
        }
        let named = self.client.get::<Reply>("/kt/epochs").await?.epochs;
        let newest = named.first().ok_or_else(|| Error::other("Proton named no tree of keys"))?;
        if newest.id < least {
            return Err(Error::other("Proton has no tree of keys new enough yet").into());
        }
        Ok(Tree { id: newest.id, root: newest.check(now, logs)?, read: now })
    }
}

#[cfg(test)]
mod tests;
