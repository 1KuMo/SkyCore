fn title(game: &mut Game<'_>) {
    if let Some(level) = game.native_client_level()
        && let Some((name, color)) = skyblock_core::take_m7_dragon_title(level)
    {
        game.titles.set_times(0, 20, 5);
        game.titles
            .set_title(::horizon_client_core::text::Text::colored(
                ::std::format!("{name} is spawning!"),
                color & 0x00ff_ffff,
            ));
    }
}
