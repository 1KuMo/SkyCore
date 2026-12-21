fn restore(
    game: &Game<'_>,
    stack: &ItemStack,
    display: DisplayContext,
    owner: Option<&OwnerState>,
    seed: i32,
    hand: CitHand,
) -> ::core::ops::ControlFlow<ItemRenderState> {
    use horizon_client::item_data::StackData;
    use horizon_core::nbt::Tag;
    use std::{cell::RefCell, sync::Arc};

    type Patch = Option<Arc<StackData>>;
    struct Cached {
        source: Arc<StackData>,
        configured: bool,
        ready: Patch,
        cooldown: Patch,
        dynamic: bool,
    }

    fn models(extra: &StackData) -> Option<(String, [Option<&'static str>; 2])> {
        let Tag::String(current) = extra.other("minecraft:item_model")? else {
            return None;
        };
        let current = current.to_string_lossy();
        if !current.starts_with("hypixel_skyblock:") {
            return None;
        }
        let data = extra.other("minecraft:custom_data")?;
        let Tag::String(id) = data.get("id")? else {
            return None;
        };
        let id = id.to_string_lossy();
        let mode = match data.get("td_attune_mode") {
            Some(Tag::Byte(n)) => Some(i64::from(*n)),
            Some(Tag::Short(n)) => Some(i64::from(*n)),
            Some(Tag::Int(n)) => Some(i64::from(*n)),
            Some(Tag::Long(n)) => Some(*n),
            _ => None,
        };
        let quiver = data.get("quiver_arrow").is_some();
        let selected = [false, true].map(|cooldown| {
            skyblock_core::detexturify_model(&current, &id, mode, quiver, cooldown)
                .filter(|model| !model.starts_with("hypixel_skyblock:"))
        });
        Some((id, selected))
    }

    fn patch(extra: &StackData, model: &str, id: &str) -> Arc<StackData> {
        let mut visual = extra.clone();
        visual.set_other("minecraft:item_model", Some(Tag::String(model.into())));
        visual.set_other("minecraft:tooltip_style", None);
        if model == "minecraft:player_head"
            && extra.other("minecraft:profile").is_none()
            && let Some(texture) = skyblock_core::detexturify_head_texture(id)
        {
            let property = Tag::Compound(
                [
                    ("name".into(), Tag::String("textures".into())),
                    ("value".into(), Tag::String(texture.into())),
                ]
                .into_iter()
                .collect(),
            );
            let profile = Tag::Compound(
                [("properties".into(), Tag::List(vec![property]))]
                    .into_iter()
                    .collect(),
            );
            visual.set_other("minecraft:profile", Some(profile));
        }
        Arc::new(visual)
    }

    thread_local! {
        static CACHE: RefCell<Vec<Option<Cached>>> = const { RefCell::new(Vec::new()) };
    }
    let Some(extra) = &stack.extra else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let visual = CACHE.with_borrow_mut(|cache| {
        const SLOTS: usize = 256;
        if cache.is_empty() {
            cache.resize_with(SLOTS, || None);
        }
        let address = Arc::as_ptr(extra) as usize;
        let slot = &mut cache[(address.rotate_right(4) ^ (address >> 12)) % SLOTS];
        let configured = skyblock_core::detexturify_configured();
        if slot.as_ref().is_none_or(|entry| {
            entry.configured != configured || !Arc::ptr_eq(&entry.source, extra)
        }) {
            // Holding the source Arc prevents address reuse and makes mutations
            // copy-on-write. Only the visual data is cached, never the pose.
            let (ready, cooldown, dynamic) =
                models(extra).map_or((None, None, false), |(id, [ready, cooldown])| {
                    let ready_patch = ready.map(|model| patch(extra, model, &id));
                    let dynamic = ready != cooldown;
                    let cooldown_patch = if dynamic {
                        cooldown.map(|model| patch(extra, model, &id))
                    } else {
                        None
                    };
                    (ready_patch, cooldown_patch, dynamic)
                });
            *slot = Some(Cached {
                source: extra.clone(),
                configured,
                ready,
                cooldown,
                dynamic,
            });
        }
        let entry = slot.as_ref().unwrap();
        if entry.dynamic {
            let info = game.res.items().get(&stack.item);
            let group =
                horizon_client::cooldowns::group(stack, info.and_then(|i| i.use_cooldown.as_ref()));
            if game.cooldowns.is_on_cooldown(&group) {
                return entry.cooldown.clone();
            }
        }
        entry.ready.clone()
    });
    let Some(visual) = visual else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let mut stack = stack.clone();
    stack.extra = Some(visual);
    ::core::ops::ControlFlow::Break(game.resolve_item_in_hand(&stack, display, owner, seed, hand))
}
