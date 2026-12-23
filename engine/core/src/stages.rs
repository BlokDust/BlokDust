//! Stage blocks' inner worlds (SCOPE-0006). The host owns each inner engine and lends it to the
//! outer one, which runs it in step with itself. This file holds every pointer between them.
#![allow(unsafe_code)]

use crate::config::{BlockId, MAX_STAGES};
use crate::engine::{CommandSender, Engine, EngineConfig};
use crate::memory::{OutOfMemory, room};
use std::ptr::NonNull;

/// An inner engine lent to an outer one.
#[derive(Clone, Copy, Debug)]
pub struct StageLink(NonNull<Engine>);

// SAFETY: whichever thread runs the outer engine is the one that uses the link.
unsafe impl Send for StageLink {}

impl StageLink {
    /// # Safety
    /// `inner` must stay valid until it is detached, its block is gone or the outer engine is, and
    /// must not be used through anything else while the outer engine is in use.
    pub unsafe fn new(inner: NonNull<Engine>) -> Self {
        Self(inner)
    }

    pub fn address(self) -> *mut Engine {
        self.0.as_ptr()
    }

    pub(crate) fn engine(&mut self) -> &mut Engine {
        // SAFETY: `new`'s caller keeps it valid and leaves it to the outer engine, which is
        // borrowed mutably (`&mut self`) while it reaches in.
        unsafe { self.0.as_mut() }
    }
}

/// An inner engine, and where to queue commands for it.
struct Inner {
    stage: BlockId,
    engine: NonNull<Engine>,
    sender: CommandSender,
}

/// An engine together with the inner worlds of its Stage blocks.
pub struct EngineTree {
    root: Box<Engine>,
    sender: CommandSender,
    inner: Vec<Inner>,
    config: EngineConfig,
}

// SAFETY: it owns every engine it points to, and engines are Send.
unsafe impl Send for EngineTree {}

impl Drop for EngineTree {
    fn drop(&mut self) {
        for inner in self.inner.drain(..) {
            // SAFETY: made by `Box::into_raw` in `make_inner` and freed only once, here or in
            // `collect`; the root does not run again.
            drop(unsafe { Box::from_raw(inner.engine.as_ptr()) });
        }
    }
}

impl EngineTree {
    pub fn new(config: EngineConfig) -> Result<Self, OutOfMemory> {
        let (root, sender) = Engine::new(&config)?;
        Ok(Self { root, sender, inner: room(MAX_STAGES)?, config })
    }

    pub fn root(&mut self) -> &mut Engine {
        &mut self.root
    }

    pub fn sender(&mut self) -> &mut CommandSender {
        &mut self.sender
    }

    /// The inner world of Stage block `stage`, made and attached on first use, with its queue. A
    /// block that was removed and added again gets a fresh one. None if there is no such block.
    pub fn stage(
        &mut self,
        stage: BlockId,
    ) -> Result<Option<(&mut Engine, &mut CommandSender)>, OutOfMemory> {
        self.root.prime();
        self.collect();
        let at = match self.inner.iter().position(|inner| inner.stage == stage) {
            Some(at) => at,
            None => match self.make_inner(stage)? {
                Some(at) => at,
                None => return Ok(None),
            },
        };
        let inner = &mut self.inner[at];
        // SAFETY: owned by this tree, and the root is not running: `self` is borrowed mutably.
        Ok(Some((unsafe { inner.engine.as_mut() }, &mut inner.sender)))
    }

    /// The inner world of `stage` if it is attached, else the outer one.
    pub fn viewed(&mut self, stage: BlockId) -> &mut Engine {
        match self.root.stage(stage) {
            // SAFETY: as in `stage`; only this tree attaches engines to its root.
            Some(link) => unsafe { &mut *link.address() },
            None => &mut self.root,
        }
    }

    fn make_inner(&mut self, stage: BlockId) -> Result<Option<usize>, OutOfMemory> {
        let (engine, sender) = Engine::inner(&self.root.inheritance(), &self.config)?;
        let engine = NonNull::from(Box::leak(engine));
        // SAFETY: freed only after it is detached (`collect`) or with the root (`drop`), and only
        // reached through `&mut self` meanwhile.
        let link = unsafe { StageLink::new(engine) };
        if !self.root.attach_stage(stage, Some(link)) {
            // SAFETY: leaked above and attached nowhere.
            drop(unsafe { Box::from_raw(engine.as_ptr()) });
            return Ok(None);
        }
        self.inner.push(Inner { stage, engine, sender });
        Ok(Some(self.inner.len() - 1))
    }

    /// Frees the worlds whose block is gone.
    fn collect(&mut self) {
        let root = &self.root;
        self.inner.retain(|inner| {
            let link = root.stage(inner.stage);
            let attached = link.is_some_and(|link| link.address() == inner.engine.as_ptr());
            if !attached {
                // SAFETY: made by `make_inner`, and the root no longer points at it.
                drop(unsafe { Box::from_raw(inner.engine.as_ptr()) });
            }
            attached
        });
    }
}
