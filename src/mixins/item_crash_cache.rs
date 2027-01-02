fn cached_details(
    stack: &ItemStack,
    foil: bool,
) -> ::core::ops::ControlFlow<[(&'static str, String); 3]> {
    use horizon_client::item_data::StackData;
    use skyblock_core::item_crash_cache::ComponentDebugCache;
    use std::cell::RefCell;

    thread_local! {
        static CACHE: RefCell<ComponentDebugCache<StackData>> =
            RefCell::new(ComponentDebugCache::default());
    }
    let components = stack.extra.as_ref().map_or_else(
        || "{}".to_owned(),
        |extra| CACHE.with(|cache| cache.borrow_mut().format(extra)),
    );
    // Keep all original report keys and values. Only the expensive Debug
    // formatting of an unchanged Arc<StackData> is memoized.
    ::core::ops::ControlFlow::Break([
        ("Item Type", stack.item.to_string()),
        ("Item Components", components),
        ("Item Foil", foil.to_string()),
    ])
}
