// The mixin binding compares the operation type textually: keep it on one
// line (attributes are forbidden on helper functions).
fn memoize_gui_stack(
    stack: &mod_api::ItemStack,
    operation: impl FnOnce(&mod_api::ItemStack) -> Result<horizon_client::items::ItemStack, mod_api::StackWriteError>,
) -> Result<horizon_client::items::ItemStack, mod_api::StackWriteError> {
    use horizon_client::items::ItemStack as EngineStack;
    use mod_api::__private::{item_stack_nested, item_stack_origin};
    use std::{
        cell::RefCell,
        hash::{Hash, Hasher},
    };

    fn same(a: &mod_api::ItemStack, b: &mod_api::ItemStack) -> bool {
        let components = match (a.components(), b.components()) {
            (None, None) => true,
            (Some(a), Some(b)) => std::ptr::eq(a, b),
            _ => false,
        };
        components
            && a.item() == b.item()
            && a.count() == b.count()
            && a.damage_component() == b.damage_component()
            && a.provenance_flagged() == b.provenance_flagged()
            && item_stack_origin(a) == item_stack_origin(b)
            && item_stack_nested(a) == item_stack_nested(b)
    }

    const SLOTS: usize = 512;
    thread_local! {
        static CACHE: RefCell<Vec<Option<(mod_api::ItemStack, EngineStack)>>> =
            const { RefCell::new(Vec::new()) };
    }
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    stack.item().hash(&mut hash);
    stack.components().map(std::ptr::from_ref).hash(&mut hash);
    let index = hash.finish() as usize % SLOTS;
    if let Some(drawable) = CACHE.with_borrow(|cache| {
        let (previous, drawable) = cache.get(index)?.as_ref()?;
        same(previous, stack).then(|| drawable.clone())
    }) {
        return Ok(drawable);
    }
    let drawable = operation(stack)?;
    CACHE.with_borrow_mut(|cache| {
        if cache.is_empty() {
            cache.resize_with(SLOTS, || None);
        }
        // Retaining the source keeps its component identity unique; mutations
        // use copy-on-write. Only read-side drawing uses this cache.
        cache[index] = Some((stack.clone(), drawable.clone()));
    });
    Ok(drawable)
}
