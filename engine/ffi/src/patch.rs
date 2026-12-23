use crate::guard;
use crate::layout::RawCommand;
use blokdust_patch::Loaded;
use std::slice;

/// A patch, or why there is none.
pub struct NativePatch {
    loaded: Loaded,
    reason: Option<String>,
    stages: Vec<(u32, Self)>,
}

#[repr(C)]
pub struct Text {
    start: *const u8,
    size: usize,
}

impl Text {
    fn of(text: &str) -> Self {
        Self { start: text.as_ptr(), size: text.len() }
    }
}

impl NativePatch {
    fn new(mut loaded: Loaded) -> Self {
        let stages = std::mem::take(&mut loaded.stages);
        let stages = stages.into_iter().map(|(block, inner)| (block, Self::new(inner)));
        Self { stages: stages.collect(), loaded, reason: None }
    }

    fn failed(reason: String) -> Self {
        Self { loaded: Loaded::default(), reason: Some(reason), stages: Vec::new() }
    }
}

/// Writes `value` when there is one.
///
/// # Safety
/// `out` holds a value.
unsafe fn give<T>(value: Option<T>, out: *mut T) -> bool {
    let given = value.is_some();
    if let Some(value) = value {
        // SAFETY: this function's own contract.
        unsafe { out.write(value) };
    }
    given
}

/// # Safety
/// `json` holds `size` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bde_patch_load(json: *const u8, size: usize) -> Box<NativePatch> {
    // SAFETY: this function's own contract.
    let json = unsafe { slice::from_raw_parts(json, size) };
    let loaded = guard(Err("the patch could not be read".into()), || {
        blokdust_patch::load(&blokdust_patch::parse(json).ok_or("not JSON")?)
    });
    Box::new(loaded.map_or_else(NativePatch::failed, NativePatch::new))
}

#[unsafe(no_mangle)]
pub extern "C" fn bde_patch_free(patch: Option<Box<NativePatch>>) {
    drop(patch);
}

/// # Safety
/// `reason` holds a text.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bde_patch_failed(patch: &NativePatch, reason: *mut Text) -> bool {
    // SAFETY: this function's own contract.
    unsafe { give(patch.reason.as_deref().map(Text::of), reason) }
}

#[unsafe(no_mangle)]
pub extern "C" fn bde_patch_seed(patch: &NativePatch) -> u64 {
    patch.loaded.seed
}

#[unsafe(no_mangle)]
pub extern "C" fn bde_patch_command_count(patch: &NativePatch) -> usize {
    patch.loaded.commands.len()
}

/// # Safety
/// `out` holds a command.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bde_patch_command(
    patch: &NativePatch,
    index: usize,
    out: *mut RawCommand,
) {
    let command = patch.loaded.commands.get(index).copied();
    // SAFETY: this function's own contract.
    unsafe { give(command.map(RawCommand::from), out) };
}

/// # Safety
/// `name` holds a text and `id` an id.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bde_patch_id(
    patch: &NativePatch,
    index: usize,
    name: *mut Text,
    id: *mut u32,
) -> bool {
    let entry = patch.loaded.ids.iter().nth(index);
    // SAFETY: this function's own contract.
    unsafe { give(entry.map(|entry| *entry.1), id) && give(entry.map(|e| Text::of(e.0)), name) }
}

/// # Safety
/// `text` holds a text.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bde_patch_warning(
    patch: &NativePatch,
    index: usize,
    text: *mut Text,
) -> bool {
    // SAFETY: this function's own contract.
    unsafe { give(patch.loaded.warnings.get(index).map(|warning| Text::of(warning)), text) }
}

/// # Safety
/// `block` holds an id.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bde_patch_stage(
    patch: &NativePatch,
    index: usize,
    block: *mut u32,
) -> Option<&NativePatch> {
    let (id, inner) = patch.stages.get(index)?;
    // SAFETY: this function's own contract.
    unsafe { block.write(*id) };
    Some(inner)
}
