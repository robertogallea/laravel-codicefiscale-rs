//! Omocodia: resolving collisions by substituting digits with letters.
//!
//! Any of the 2^7 = 128 subsets of seven fixed positions may be substituted
//! independently, so omocodia is a per-position combination, not a
//! cumulative level.

use std::fmt;

use crate::CodiceFiscale;
use crate::codice_fiscale::LENGTH;

/// The seven omocodia-eligible positions (0-indexed within the 16-character
/// code): the year digits, the day digits and the last three digits of the
/// birthplace code. The birthplace code's prefix letter is never replaced.
pub const OMOCODIA_POSITIONS: [usize; 7] = [6, 7, 9, 10, 12, 13, 14];

const DIGIT_TO_LETTER: &[u8; 10] = b"LMNPQRSTUV";

fn letter_to_digit(byte: u8) -> Option<u8> {
    DIGIT_TO_LETTER
        .iter()
        .position(|&letter| letter == byte)
        .map(|digit| b'0' + digit as u8)
}

/// A subset of the seven [`OMOCODIA_POSITIONS`].
///
/// Bit `i` of [`bits`](Self::bits) (least significant first) stands for
/// `OMOCODIA_POSITIONS[i]`, so bit 0 is position 6 and bit 6 is position 14.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct OmocodiaPositions(u8);

impl OmocodiaPositions {
    /// No position substituted: the canonical form.
    pub const NONE: Self = Self(0);
    /// All seven positions substituted.
    pub const ALL: Self = Self(0b111_1111);

    /// Builds a set from a bit mask; `None` if bits above the seventh are set.
    pub const fn from_bits(bits: u8) -> Option<Self> {
        if bits <= Self::ALL.0 {
            Some(Self(bits))
        } else {
            None
        }
    }

    /// Builds a set from code positions (0-indexed, each one of
    /// [`OMOCODIA_POSITIONS`]); `None` if any position is not eligible.
    pub fn from_positions(positions: &[usize]) -> Option<Self> {
        let mut bits = 0;
        for position in positions {
            let bit = OMOCODIA_POSITIONS.iter().position(|p| p == position)?;
            bits |= 1 << bit;
        }
        Some(Self(bits))
    }

    /// The bit mask, see the type documentation for the layout.
    pub const fn bits(self) -> u8 {
        self.0
    }

    /// Whether the code position (0-indexed) is in the set.
    pub fn contains(self, position: usize) -> bool {
        OMOCODIA_POSITIONS
            .iter()
            .position(|&p| p == position)
            .is_some_and(|bit| self.0 & (1 << bit) != 0)
    }

    /// How many positions are in the set.
    pub const fn len(self) -> u32 {
        self.0.count_ones()
    }

    /// Whether the set is empty.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The code positions in the set, in ascending order.
    pub fn positions(self) -> impl Iterator<Item = usize> {
        OMOCODIA_POSITIONS
            .into_iter()
            .enumerate()
            .filter(move |(bit, _)| self.0 & (1 << bit) != 0)
            .map(|(_, position)| position)
    }
}

impl fmt::Debug for OmocodiaPositions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.positions()).finish()
    }
}

impl CodiceFiscale {
    /// The positions of this code currently holding an omocodia letter.
    pub fn omocodia_positions(&self) -> OmocodiaPositions {
        let bytes = self.as_str().as_bytes();
        let mut bits = 0;
        for (bit, &position) in OMOCODIA_POSITIONS.iter().enumerate() {
            if letter_to_digit(bytes[position]).is_some() {
                bits |= 1 << bit;
            }
        }
        OmocodiaPositions(bits)
    }

    /// How many of the seven eligible positions are letter-substituted, from
    /// 0 (canonical) to 7. A count, not an ordinal: distinct combinations can
    /// share a count, so it never identifies one variant.
    pub fn omocodia_level(&self) -> u32 {
        self.omocodia_positions().len()
    }

    /// The canonical form: no omocodia substitution, check character
    /// recomputed. Every one of a person's 128 codes shares it.
    pub fn canonical(&self) -> CodiceFiscale {
        self.omocodia_variant(OmocodiaPositions::NONE)
    }

    /// The code of this person with exactly `positions` letter-substituted
    /// and a freshly computed check character. Works from any variant.
    pub fn omocodia_variant(&self, positions: OmocodiaPositions) -> CodiceFiscale {
        let mut bytes: [u8; LENGTH] = self.as_str().as_bytes().try_into().expect("16 bytes");
        for (bit, &position) in OMOCODIA_POSITIONS.iter().enumerate() {
            let digit = letter_to_digit(bytes[position]).unwrap_or(bytes[position]);
            bytes[position] = if positions.0 & (1 << bit) != 0 {
                DIGIT_TO_LETTER[usize::from(digit - b'0')]
            } else {
                digit
            };
        }
        CodiceFiscale::from_prefix(&bytes[..LENGTH - 1])
    }

    /// All 128 codes of this person, canonical first, in the order the PHP
    /// package yields them: counting up with the first eligible position
    /// (6) as the most significant bit and the last (14) as the least.
    pub fn omocodia_variants(&self) -> impl Iterator<Item = CodiceFiscale> + '_ {
        (0..=OmocodiaPositions::ALL.0).map(|index| {
            let bits = index.reverse_bits() >> 1;
            self.omocodia_variant(OmocodiaPositions(bits))
        })
    }

    /// Whether both codes share a canonical form, i.e. describe the same
    /// person-derived data regardless of omocodia or check character.
    pub fn is_equivalent_to(&self, other: &CodiceFiscale) -> bool {
        self.canonical() == other.canonical()
    }
}
