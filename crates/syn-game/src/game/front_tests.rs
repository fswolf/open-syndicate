//! Skip without game data; the choice itself without *American Revolt*'s, too.

use super::*;

/// Just started, with no sound.
fn begun() -> Option<Game> {
    let mut game = Game::new(syn_formats::data_dir_for_tests()?).unwrap();
    (game.audio, game.menu.setup.sound) = (None, false);
    Some(game)
}

fn turns(game: &mut Game, n: u32) {
    for at in 0..n {
        let ticks = game.ticks + 7;
        let hundredths = (at * 6 % 6000) as u16;
        game.turn_at(Clock { hundredths, ticks });
    }
}

#[test]
fn the_game_chosen_is_the_one_that_begins() {
    for (key, edition) in [
        (Key::Left, Edition::Syndicate),
        (Key::Right, Edition::Revolt),
    ] {
        let Some(mut g) = begun() else { return };
        if !g.choosing() {
            // Only one is there: it has begun, by its film.
            assert!(g.intro.is_some() && g.revolt.is_none());
            return;
        }
        // Nothing of the game's goes on behind it, however long it is up.
        turns(&mut g, 600);
        assert!(g.choosing() && g.intro.is_none() && !g.quit);
        assert!(!g.open_network() && !g.open_together());
        g.start_key(key);
        assert_eq!(chosen(&g.settings), edition);
        // Not written to the player's own settings from here.
        g.play(chosen(&g.settings));
        assert_eq!(g.files.edition, edition);
        assert!(!g.choosing() && g.intro.is_some() && g.notice.is_none());
        g.key(0x39, true);
        turns(&mut g, 3);
        assert!(g.intro.is_none());
    }
}

#[test]
fn escape_on_it_is_the_way_out() {
    let Some(mut g) = begun() else { return };
    if !g.choosing() {
        return;
    }
    turns(&mut g, 40);
    g.start_key(Key::Back);
    turns(&mut g, 31);
    assert!(!g.quit);
    turns(&mut g, 1);
    assert!(g.quit);
}

#[test]
fn no_film_leads_to_the_title() {
    let Some(mut g) = begun() else { return };
    g.settings.intro = false;
    g.play(Edition::Revolt);
    assert!(g.intro.is_none() && !g.choosing() && g.notice.is_none());
}
