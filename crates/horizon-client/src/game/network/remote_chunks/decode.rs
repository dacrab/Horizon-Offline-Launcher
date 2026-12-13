//! Wire decoding helpers for `remote_chunks`: biome containers, packed
//! entries, and light nibble layers, as pure functions over slices and readers.
use horizon_client::chunk::{BIOME_STRATEGY, known_block_state, known_blocks_only};
use horizon_core::paletted::{PalettedContainer, Strategy, storage_len};
use horizon_protocol::buf::Reader;

#[inline]
pub(super) fn all_distinct(s: &[u32]) -> bool {
    for i in 1..s.len() {
        if s[..i].contains(&s[i]) {
            return false;
        }
    }
    true
}

#[inline]
pub(super) fn biome_container_from_cells(cells: &[u32; 64]) -> PalettedContainer {
    let first = cells[0];
    if cells.iter().all(|&c| c == first) {
        PalettedContainer::new(BIOME_STRATEGY, first)
    } else {
        PalettedContainer::from_values(BIOME_STRATEGY, cells)
    }
}

pub(super) fn repeat_biome_layer(source: &PalettedContainer, layer: usize) -> PalettedContainer {
    if source.bits() == 0 {
        return PalettedContainer::new(BIOME_STRATEGY, source.get(0));
    }
    let base = layer * 16;
    let cells: [u32; 64] = std::array::from_fn(|j| source.get(base + (j & 15)));
    biome_container_from_cells(&cells)
}

pub(super) fn unpack_wire_biomes(words: &[u64], bits: u8, out: &mut [u32; 64]) {
    let per = 64 / usize::from(bits);
    let mask = (1u64 << bits) - 1;
    let mut idx = 0;
    for &w in words {
        let mut word = w;
        let end = (idx + per).min(64);
        while idx < end {
            out[idx] = (word & mask) as u32;
            word >>= bits;
            idx += 1;
        }
    }
}

pub(super) fn unpack_wire_biomes_be(raw_words: &[u8], bits: u8, out: &mut [u32; 64]) {
    let per = 64 / usize::from(bits);
    let mask = if bits == 32 {
        u64::from(u32::MAX)
    } else {
        (1u64 << bits) - 1
    };
    let mut idx = 0;
    let (raw_chunks, _) = raw_words.as_chunks::<8>();
    for chunk in raw_chunks {
        let mut word = u64::from_be_bytes(*chunk);
        let end = (idx + per).min(64);
        while idx < end {
            out[idx] = (word & mask) as u32;
            word >>= bits;
            idx += 1;
        }
    }
}

pub(super) fn decode_block_container(
    r: &mut Reader<'_>,
    ours: Strategy,
    keep: bool,
) -> Result<Option<PalettedContainer>, String> {
    let wire = r.u8().map_err(|e| e.to_string())?;
    if wire == 0 {
        let raw = r.varint().map_err(|e| e.to_string())? as u32;
        if !keep {
            return Ok(None);
        }
        let v = if known_block_state(raw) && u64::from(raw) >> ours.global_bits == 0 {
            raw
        } else {
            0
        };
        return Ok(Some(PalettedContainer::new(ours, v)));
    }
    let (has_palette, bits) = if wire <= 4 {
        (true, 4)
    } else if wire <= 8 {
        (true, wire)
    } else {
        (false, 16u8.max(wire))
    };
    if bits > 32 {
        return Err(format!("{bits} bits per entry, more than 32"));
    }
    let word_count = storage_len(bits, 4096);
    if !keep {
        if has_palette {
            let n = r.count(1 << bits).map_err(|e| e.to_string())?;
            for _ in 0..n {
                let _ = r.varint().map_err(|e| e.to_string())?;
            }
        }
        let _ = r.bytes(word_count * 8).map_err(|e| e.to_string())?;
        return Ok(None);
    }
    let palette = if has_palette {
        let n = r.count(1 << bits).map_err(|e| e.to_string())?;
        let mut palette = Vec::with_capacity(n);
        for _ in 0..n {
            palette.push(r.varint().map_err(|e| e.to_string())? as u32);
        }
        palette
    } else {
        Vec::new()
    };
    let raw_words = r.bytes(word_count * 8).map_err(|e| e.to_string())?;
    let (raw_chunks, _) = raw_words.as_chunks::<8>();
    let words: Vec<u64> = raw_chunks.iter().map(|b| u64::from_be_bytes(*b)).collect();
    // A global section is as wide as the server's registry: 16 bits from a
    // vanilla server, wider from a Horizon host with the same content mods.
    // Read it at that width, then widen or narrow it to ours.
    let strategy = if ours.wire_has_palette(bits) {
        ours
    } else {
        Strategy::blocks(bits)
    };
    let mut blocks = known_blocks_only(
        PalettedContainer::from_wire(strategy, bits, palette, words).map_err(|e| e.to_string())?,
    );
    if blocks.bits() != 0
        && let Some(v) = blocks.uniform()
    {
        blocks = PalettedContainer::new(ours, v);
    }
    Ok(Some(blocks))
}

#[inline]
pub(super) fn uniform_nibble_layer(slice: &[u8]) -> Option<u8> {
    let first = *slice.first()?;
    if (first & 15) != (first >> 4) {
        return None;
    }
    let word = u64::from_ne_bytes([first; 8]);
    let (chunks, rem) = slice.as_chunks::<8>();
    if chunks.iter().all(|c| u64::from_ne_bytes(*c) == word) && rem.iter().all(|&b| b == first) {
        Some(first & 15)
    } else {
        None
    }
}

#[inline]
pub(super) fn copy_nibble_layer(slice: &[u8]) -> Box<[u8; 2048]> {
    let mut out = Box::new([0u8; 2048]);
    out.copy_from_slice(slice);
    out
}

#[inline]
pub(super) fn unpack_bottom_row(slice: &[u8], above: &mut [u8; 256]) -> Option<u8> {
    let row = &slice[..128];
    if let Some(u) = uniform_nibble_layer(row) {
        return Some(u);
    }
    let (pairs, _) = above.as_chunks_mut::<2>();
    for (pair, &byte) in pairs.iter_mut().zip(row) {
        pair[0] = byte & 15;
        pair[1] = byte >> 4;
    }
    None
}

#[inline]
pub(super) fn nibble_slice(slice: &[u8], i: usize) -> u8 {
    (slice[i >> 1] >> ((i & 1) << 2)) & 15
}

pub(super) fn combine_sky_and_block(sky: &[u8], block: &[u8]) -> Box<[u8; 4096]> {
    let mut out = Box::new([0u8; 4096]);
    let (pairs, _) = out.as_chunks_mut::<2>();
    for (pair, (&s, &b)) in pairs.iter_mut().zip(sky.iter().zip(block)) {
        pair[0] = ((s & 0x0F) << 4) | (b & 0x0F);
        pair[1] = (s & 0xF0) | (b >> 4);
    }
    out
}
