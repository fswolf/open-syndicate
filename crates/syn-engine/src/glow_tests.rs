//! Unit tests of the light; how it falls on a picture is tested on the game's own files
//! (`syn-mission`).

use super::*;
use crate::{edition::Edition, testing::FLOOR};
use syn_formats::map::Map;

/// 128 x 96 tiles of floor and over it, two layers high, a wall along x = 20 from y = 10 to 29,
/// with a gap at y = 20. Tile 5 is floor and wall alike, and everything else air.
fn walled() -> Surface {
    let mut columns = vec![0; 128 * 96 * 12];
    for y in 0..96 {
        for x in 0..128 {
            let wall = x == 20 && (10..30).contains(&y) && y != 20;
            let high = if wall { 3 } else { 1 };
            columns[(y * 128 + x) * 12..][..high].fill(5);
        }
    }
    let mut kinds = [0; 256];
    kinds[5] = FLOOR;
    Surface::new(
        Edition::Syndicate,
        Map::of_columns((128, 96, 12), columns),
        &kinds,
    )
    .unwrap()
}

/// The middle of a tile, standing on the floor.
fn on(x: i32, y: i32) -> Point {
    (x * 256 + 128, y * 256 + 128, 128)
}

fn lamp(at: Point, reach: i32, strength: f32) -> Lamp {
    Lamp {
        at,
        reach,
        strength,
        thing: 0,
    }
}

#[test]
fn a_pixel_is_a_place_of_the_box_drawn_there() {
    // Tile (5, 3) of the lowest layer: its top is at 128 and its upper corner, (1280, 768), at
    // ((x - y) / 8, (x + y) / 16 - 128 / 8 + 16) = (64, 128) of the map's picture.
    let tile = (5, 3, 0);
    let up = |x, y| Spot {
        at: (x, y, 128),
        faces: Faces::Up,
    };
    assert_eq!(spot((64, 128), tile), up(1280, 768));
    // Its middle is 16 further down; 16 right of that x is 64 more and y 64 less.
    assert_eq!(spot((64, 144), tile), up(1408, 896));
    assert_eq!(spot((80, 144), tile), up(1472, 832));
    // 40 down it is over the lower corner (32 down), 8 pixels on the edge between the sides:
    // some half way down the box, on the one along x or y by which side of the edge.
    let right = spot((66, 168), tile);
    assert_eq!((right.at.0, right.faces), (1536, Faces::X));
    let left = spot((62, 168), tile);
    assert_eq!((left.at.1, left.faces), (1024, Faces::Y));
    assert!(right.at.2 == 56 && left.at.2 == 56);
    // Whatever pixel it is, the point is in the box and is drawn there again, but for the seam.
    for v in 128..176 {
        for u in 32..96 {
            let s = spot((u, v), tile);
            let (x, y, z) = s.at;
            assert!((1280..=1536).contains(&x) && (768..=1024).contains(&y));
            assert!((0..=128).contains(&z));
            // (The corners of its picture that no box fills are left out.)
            let (du, dv) = ((u - 64).abs(), v - 128);
            if dv >= du / 2 && dv <= 48 - du / 2 {
                let again = ((x - y) / 8, (x + y) / 16 - z / 8 + 16);
                let off = (again.0 - u).abs() + (again.1 - v).abs();
                assert!(off <= 6, "{u} {v}: {s:?} {again:?}");
            }
        }
    }
}

#[test]
fn light_stops_at_what_is_solid() {
    let s = walled();
    let up = |(x, y, z): Point| (x, y, z + 100);
    // On one side of the wall, along it and away from it.
    assert!(clear(&s, up(on(18, 12)), up(on(16, 25))));
    // Through it, either way, and slantwise.
    assert!(!clear(&s, up(on(18, 15)), up(on(22, 15))));
    assert!(!clear(&s, up(on(22, 15)), up(on(18, 15))));
    assert!(!clear(&s, up(on(18, 12)), up(on(23, 17))));
    // By the gap, round the end, and over the top of it.
    assert!(clear(&s, up(on(18, 20)), up(on(22, 20))));
    assert!(clear(&s, up(on(18, 31)), up(on(22, 31))));
    let high = |(x, y, z): Point| (x, y, z + 0x180);
    assert!(clear(&s, high(on(18, 15)), high(on(22, 15))));
    // Not from under the floor; and the boxes the ends are in do not count.
    assert!(!clear(&s, (100, 100, 200), (100, 900, -200)));
    assert!(clear(&s, on(20, 15), up(on(19, 15))));
    assert!(clear(&s, on(3, 3), on(3, 3)));
    // Off the map there is nothing in the way.
    assert!(clear(&s, (-5000, 300, 200), (300, 300, 200)));
}

#[test]
fn light_falls_off_and_only_on_what_faces_it() {
    let s = walled();
    let fire = (15 * 256 + 128, 15 * 256 + 128, 128 + 160);
    let floor = |x: i32, y: i32| Spot {
        at: on(x, y),
        faces: Faces::Up,
    };
    let light = |spot| on_spot(&s, spot, fire, 832);
    let along: Vec<f32> = (15..20).map(|x| light(floor(x, 15))).collect();
    assert!(along.windows(2).all(|w| w[0] > w[1]), "{along:?}");
    assert!(along[0] > 0.8 && along[4] == 0.0);
    // Behind the wall it is dark however far it would go.
    let far = |spot| on_spot(&s, spot, fire, 4000);
    assert!(far(floor(19, 15)) > 0.1 && far(floor(22, 15)) == 0.0);
    // The wall's side that is seen looks to x = 21 and on: from there it is lit, from here not.
    let wall = Spot {
        at: (21 * 256, 15 * 256 + 128, 300),
        faces: Faces::X,
    };
    assert_eq!(far(wall), 0.0);
    let there = (23 * 256, 15 * 256 + 128, 300);
    assert!(on_spot(&s, wall, there, 832) > 0.3);
}

#[test]
fn lamps_in_one_place_are_one() {
    let at = on(5, 5);
    let near = (at.0 + 63, at.1 - 63, at.2);
    let one = together(vec![lamp(at, 512, 0.3), lamp(near, 512, 0.4)]);
    assert_eq!(one.len(), 1);
    // By the squares, 0.5; where the stronger of them is.
    assert!((one[0].strength - 0.5).abs() < 1e-6 && one[0].at == near);
    let far = (at.0 + 64, at.1, at.2);
    assert_eq!(
        together(vec![lamp(at, 512, 0.3), lamp(far, 512, 0.4)]).len(),
        2
    );
    // Not those of another kind; and none so weak that it is not seen.
    let three = [lamp(at, 512, 0.3), lamp(at, 640, 0.4), lamp(at, 832, 0.01)];
    assert_eq!(together(three.to_vec()).len(), 2);
    // The strongest of too many.
    let many = (0..100).map(|n| lamp(on(n, 5), 512, 0.1 + n as f32 / 100.0));
    let kept = together(many.collect());
    assert_eq!(kept.len(), MOST);
    assert!(kept.iter().all(|l| l.strength > 0.6));
}

#[test]
fn a_colour_in_the_light_is_never_darker() {
    for c in [0x000000, 0xFFFFFF, 0x4D6124, 0xAF5D61, 0x0000FF] {
        assert_eq!(lit(c, 0), c);
        for l in 0..255 {
            let (a, b) = (lit(c, l), lit(c, l + 1));
            for shift in [0, 8, 16] {
                assert!(a >> shift & 0xFF <= b >> shift & 0xFF);
            }
        }
    }
    // Of a fire: more red than green and more green than blue comes to grey.
    let c = lit(0x404040, 200);
    assert!(c >> 16 > c >> 8 & 0xFF && c >> 8 & 0xFF > c & 0xFF);
}
