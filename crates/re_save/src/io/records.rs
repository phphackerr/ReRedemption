//! Shared actor and item records used in campaigns and world snapshots.
use super::*;
pub(crate) fn base_record(kind: u32, guid: u32, name: &str) -> Vec<u8> {
    let mut b = vec![0; 288];
    put(&mut b, 0, kind);
    put(&mut b, 4, 30);
    put(&mut b, 8, guid);
    fixed(&mut b, 12, 32, name);
    fixed(&mut b, 44, 32, &name.to_ascii_uppercase());
    for at in [76, 80, 84] {
        put(&mut b, at, u32::MAX);
    }
    transform(&mut b, 88, [0.; 3], 0.);
    transform(&mut b, 136, [0.; 3], 0.);
    put(&mut b, 188, 0x10000000);
    put(&mut b, 196, 2);
    put(&mut b, 200, 14f32.to_bits());
    put(&mut b, 208, 6f32.to_bits());
    // No motion override. Render mode zero keeps the template's model.
    put(&mut b, 252, 31);
    for (at, value) in [(260, 33), (264, 34), (268, 35), (280, 32)] {
        put(&mut b, at, value);
    }
    b
}
pub(crate) fn actor_record(name: &str, player: bool) -> Vec<u8> {
    let mut b = base_record(if player { 7 } else { 0 }, 5, name);
    put(&mut b, 188, 0x16000000);
    put(&mut b, 192, 12);
    put(&mut b, 200, 32f32.to_bits());
    put(&mut b, 208, 128f32.to_bits());
    put(&mut b, 236, 1);
    let actor = b.len();
    append(&mut b, &[36, 0x21008000, 0x1000]);
    b.extend_from_slice(&[2, 20]);
    append(&mut b, &[0, 0, 0, 1]);
    b.resize(actor + 64, 0);
    if player {
        fixed(&mut b, actor + 30, 32, "brujah");
    }
    append(
        &mut b,
        &[
            100f32.to_bits(),
            100f32.to_bits(),
            115f32.to_bits(),
            250f32.to_bits(),
            1f32.to_bits(),
            1f32.to_bits(),
            0,
        ],
    );
    b.resize(actor + 328, 0);
    append(&mut b, &[38, 39, 0, 41, 0]);
    // The second equipment reference owns an inline unarmed attack.
    // The game expects a nonzero GUID here for every player.
    if player {
        append(&mut b, &[0, 4]);
        b.extend(base_record(5, 4, "punch"));
        append(&mut b, &[44, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 45]);
        b.extend_from_slice(&[0, 0]);
        append(&mut b, &[0; 7]);
    } else {
        append(&mut b, &[0; 9]);
    }
    append(&mut b, &[40, 0]);
    append(&mut b, &[0; 8]);
    append(&mut b, &[41, 0]);
    if !player {
        return b;
    }
    append(&mut b, &[43]);
    let at = b.len();
    b.resize(at + 78, 0);
    fixed(&mut b, at, 32, name);
    b
}

pub(crate) fn write_item(out: &mut Vec<u8>, kind: u32, category: u32, subtype: u32, charges: i32) {
    append(
        out,
        &[44, 0, charges as u32, 0, category, subtype, 0, 0, 0, 0, 0],
    );
    match kind {
        5 => {
            append(out, &[45]);
            out.extend([0, 0]);
        }
        6 => append(out, &[46, 0, 0]),
        _ => {}
    }
}
