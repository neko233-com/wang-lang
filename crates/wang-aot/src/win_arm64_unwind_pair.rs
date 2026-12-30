//! Verify the integer callee saves emitted by Cranelift 0.138.1 on Windows
//! ARM64. Each 16-byte push has a matching post-indexed pop. A final group
//! containing one register is pushed first. Every pair must be consecutive.
//! The generated code, unwind events and upstream opcode stream must all agree.
//! Reference: https://learn.microsoft.com/en-us/cpp/build/arm64-exception-handling

use super::win_arm64_unwind_simple::Meta;

fn err(msg: &str) -> String {
    format!("Windows ARM64 integer saves unqualified: {msg}")
}

const STP_FP_LR: u32 = 0xa9bf7bfd;
const MOV_FP_SP: u32 = 0x910003fd;
const LDP_FP_LR: u32 = 0xa8c17bfd;
const RET_LR: u32 = 0xd65f03c0;
const SET_FP: u8 = 0xe1;
const SAVE_FP_LR_X: u8 = 0x81;
const END: u8 = 0xe4;
const NOP: u8 = 0xe3;

pub(super) struct SavedRegisters {
    prologue: Vec<u32>,
    epilogue: Vec<u32>,
    // Operations common to unwinding the prologue and each epilogue.
    restores: Vec<u8>,
}

impl SavedRegisters {
    /// Validate all offsets and register identities *before* invoking the
    /// upstream encoder. It infers pairs from offsets without checking that
    /// the second physical register is the next one.
    pub(super) fn from_metadata(meta: &[Meta], saved: &[(u32, u32, u8)]) -> Result<Self, String> {
        if saved.len() > 10 {
            return Err(err("more than ten saved integer registers"));
        }
        let slots = saved.len().div_ceil(2) as u32;
        let clobbers = slots * 16;
        let [Meta::Push { at: 4, upward: 16 }, Meta::Define {
            at: 8,
            upward: 16,
            downward,
        }, tail @ ..] = meta
        else {
            return Err(err("missing exact FP/LR frame"));
        };
        if *downward != clobbers {
            return Err(err("clobber extent mismatch"));
        }
        let stack = match tail {
            [] => 0,
            [Meta::Alloc { at, bytes }]
                if *at == 12 + 4 * slots
                    && *bytes > 0
                    && *bytes % 16 == 0
                    && *bytes <= super::win_arm64_unwind_simple::FIXED_LIMIT - clobbers =>
            {
                *bytes
            }
            _ => return Err(err("unsupported fixed allocation position or size")),
        };

        let mut prologue = vec![STP_FP_LR, MOV_FP_SP];
        let mut pops = Vec::new();
        let mut unwind = Vec::new();
        let mut below = 29;
        let mut remaining = saved;
        for slot in 0..slots {
            let at = 12 + 4 * slot;
            let offset = clobbers - 16 * (slot + 1);
            let Some((&(pos, actual_offset, reg), rest)) = remaining.split_first() else {
                return Err(err("incomplete save group"));
            };
            if pos != at || actual_offset != offset || reg < 19 || reg >= below {
                return Err(err("save position, ordering or register class"));
            }
            let x = u16::from(reg - 19);
            if slot == 0 && saved.len() % 2 == 1 {
                // STR Xt,[SP,#-16]! / LDR Xt,[SP],#16. save_reg_x uses
                // (16/8)-1 for the pre-indexed magnitude.
                prologue.push(0xf81f0fe0 | u32::from(reg));
                pops.push(0xf84107e0 | u32::from(reg));
                unwind.push(0xd400 | (x << 5) | 1);
                remaining = rest;
            } else {
                let Some((&second, rest)) = rest.split_first() else {
                    return Err(err("missing second register"));
                };
                if reg + 1 >= below || second != (at, offset + 8, reg + 1) {
                    return Err(err("nonadjacent registers or invalid pair offsets"));
                }
                // STP and LDP have signed seven-bit offsets scaled by 8.
                let regs = u32::from(reg) | (u32::from(reg + 1) << 10) | (31 << 5);
                prologue.push(0xa9bf0000 | regs);
                pops.push(0xa8c10000 | regs);
                unwind.push(0xcc00 | (x << 6) | 1);
                remaining = rest;
            }
            below = reg;
        }
        if !remaining.is_empty() {
            return Err(err("trailing register save"));
        }

        let mut epilogue = Vec::new();
        let mut restores = Vec::new();
        if stack != 0 {
            prologue.push(0xd10003ff | (stack << 10));
            epilogue.push(0x910003ff | (stack << 10));
            super::win_arm64_unwind_simple::alloc_code(&mut restores, stack);
        }
        epilogue.extend(pops.into_iter().rev());
        epilogue.extend([LDP_FP_LR, RET_LR]);
        for code in unwind.into_iter().rev() {
            restores.extend(code.to_be_bytes());
        }
        Ok(Self {
            prologue,
            epilogue,
            restores,
        })
    }

    pub(super) fn code_words(&self) -> usize {
        (self.restores.len() + 2).div_ceil(4)
    }

    #[cfg(test)]
    fn verify(&self, code: &[u8], raw: &[u8], literal_abs8: &[u32]) -> Result<Vec<u8>, String> {
        self.verify_compiled(code, raw, literal_abs8, None)
    }
    pub(super) fn verify_compiled(
        &self,
        code: &[u8],
        raw: &[u8],
        literal_abs8: &[u32],
        terminal_trap: Option<u32>,
    ) -> Result<Vec<u8>, String> {
        let body = self.prologue.len();
        if code.len() < 20
            || code.len() % 4 != 0
            || code.len() / 4 > 0x3ffff
            || code.len() / 4 < body + self.epilogue.len()
        {
            return Err(err("function extent"));
        }
        let ins: Vec<_> = code
            .chunks_exact(4)
            .map(|s| u32::from_le_bytes(s.try_into().unwrap()))
            .collect();
        if !ins.starts_with(&self.prologue) {
            return Err(err("actual prologue mismatch"));
        }
        // Cranelift can place a cold trap after the normal returns.
        // UDF has no fallthrough. Require the exact producer record and
        // opcode, and continue to validate every real return and branch.
        let trap = terminal_trap == Some((code.len() - 4) as u32) && ins.last() == Some(&0xc11f);
        // A terminal intra-function B is checked against the exact entry map below.
        let jump = ins[ins.len() - 1] & 0xfc000000 == 0x14000000;
        if !ins.ends_with(&self.epilogue) && !trap && !jump {
            return Err(err("unrecognized final epilogue or terminal trap"));
        }

        let mut codes = self.restores.clone();
        codes.extend([SET_FP, SAVE_FP_LR_X]);
        if raw.len() != self.code_words() * 4
            || !raw.starts_with(&codes)
            || raw[codes.len()..].iter().any(|&byte| byte != 0xff)
        {
            return Err(err("Cranelift unwind opcodes differ"));
        }
        // SET_FP maps to the entry MOV only. The epilogue restores all
        // saves in reverse push order, then pops FP/LR and returns.
        codes.push(END);
        let epilog_index = codes.len();
        codes.extend_from_slice(&self.restores);
        codes.extend([SAVE_FP_LR_X, END]);
        while codes.len() % 4 != 0 {
            codes.push(NOP);
        }
        let words = codes.len() / 4;
        if words > 31 || epilog_index > 0x3ff {
            return Err(err("unwind metadata exceeds short header bounds"));
        }
        // Only the exact relocation-owned literal islands can be data.
        // No branch may jump into a literal or a partial unwind scope.
        let mut literals = vec![false; ins.len()];
        for &offset in literal_abs8 {
            let p = offset as usize / 4;
            if offset % 4 != 0
                || p <= body
                || p + 2 >= ins.len()
                || ins[p - 1] != 0x14000003
                || ins[p] != 0
                || ins[p + 1] != 0
                || literals[p]
                || literals[p + 1]
            {
                return Err(err("unqualified literal island layout"));
            }
            literals[p] = true;
            literals[p + 1] = true;
        }
        let mut covered = vec![false; ins.len()];
        let mut entry = vec![false; ins.len()];
        let mut scopes = Vec::new();
        for (i, &word) in ins.iter().enumerate().skip(body) {
            if literals[i] || word & 0xfffffc1f != 0xd65f0000 {
                continue;
            }
            if !ins[..=i].ends_with(&self.epilogue) {
                return Err(err("register restore or return mismatch"));
            }
            let begin = i + 1 - self.epilogue.len();
            if begin < body
                || covered[begin..=i].iter().any(|v| *v)
                || literals[begin..=i].iter().any(|v| *v)
            {
                return Err(err("overlapping prologue, epilogue or literal"));
            }
            if scopes.len() == u16::MAX as usize {
                return Err(err("epilogue count"));
            }
            covered[begin..=i].fill(true);
            entry[begin] = true;
            scopes.push((begin as u32) | ((epilog_index as u32) << 22));
        }
        if scopes.is_empty() {
            return Err(err("missing epilogue"));
        }
        for (i, &word) in ins.iter().enumerate().skip(body) {
            if literals[i] || covered[i] {
                continue;
            }
            if let Some(delta) = branch(word) {
                let dst = (i as i64)
                    .checked_add(delta)
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or_else(|| err("branch arithmetic"))?;
                if dst < body || dst >= ins.len() || literals[dst] || (covered[dst] && !entry[dst])
                {
                    return Err(err("branch enters invalid frame or literal"));
                }
            }
            // Only ordinary BLR may transfer indirectly in the body. Direct
            // call relocations are separately checked by the object writer.
            let indirect = word & 0xfe000000 == 0xd6000000;
            if stack_write(word)
                || word == MOV_FP_SP
                || (indirect && word & 0xfffffc1f != 0xd63f0000)
            {
                return Err(err("untracked stack, return or tail branch"));
            }
        }
        let mut out = super::win_arm64_unwind_simple::xdata_header(ins.len(), scopes.len(), words)?;
        for row in scopes {
            out.extend(row.to_le_bytes());
        }
        out.extend(codes);
        Ok(out)
    }
}

fn branch(word: u32) -> Option<i64> {
    let (raw, bits) = if word & 0xfc000000 == 0x14000000 {
        (word & 0x03ffffff, 26)
    } else if word & 0xff000010 == 0x54000000 || word & 0x7e000000 == 0x34000000 {
        ((word >> 5) & 0x7ffff, 19)
    } else if word & 0x7e000000 == 0x36000000 {
        ((word >> 5) & 0x3fff, 14)
    } else {
        return None;
    };
    let shift = 64 - bits;
    Some((i64::from(raw) << shift) >> shift)
}
fn stack_write(word: u32) -> bool {
    let rd = word & 31;
    let rn = (word >> 5) & 31;
    let sets_flags = word & (1 << 29) != 0;
    if rd == 31
        && !sets_flags
        && (word & 0x1f000000 == 0x11000000 || word & 0x1f200000 == 0x0b200000)
    {
        return true;
    }
    if rn == 31 && word & 0x3a000000 == 0x28000000 && matches!((word >> 23) & 3, 1 | 3) {
        return true;
    }
    rn == 31 && word & 0x3b200000 == 0x38000000 && matches!((word >> 10) & 3, 1 | 3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observed_pair_and_sparse_rejections() {
        let meta = [
            Meta::Push { at: 4, upward: 16 },
            Meta::Define {
                at: 8,
                upward: 16,
                downward: 16,
            },
        ];
        let frame = SavedRegisters::from_metadata(&meta, &[(12, 0, 19), (12, 8, 20)]).unwrap();
        let mut code = [
            STP_FP_LR, MOV_FP_SP, 0xa9bf53f3, 0x58000046, 0x14000003, 0, 0, 0xd63f00c0, 0xa8c153f3,
            LDP_FP_LR, RET_LR,
        ];
        let raw = [0xcc, 1, 0xe1, 0x81];
        let words = |ins: &[u32]| ins.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<_>>();
        assert!(frame.verify(&words(&code), &raw, &[20]).is_ok());
        for forged in [
            [(12, 0, 19), (12, 8, 21)],
            [(12, 0, 19), (12, 16, 20)],
            [(16, 0, 19), (16, 8, 20)],
        ] {
            assert!(SavedRegisters::from_metadata(&meta, &forged).is_err());
        }
        assert!(frame
            .verify(&words(&code), &[0xcc, 0, 0xe1, 0x81], &[20])
            .is_err());
        code[8] = 0xa8c157f3;
        assert!(frame.verify(&words(&code), &raw, &[20]).is_err());
        code[8] = 0xa8c153f3;
        code[4] = 0x14000002;
        assert!(frame.verify(&words(&code), &raw, &[20]).is_err());
    }
}

#[cfg(test)]
mod extended_tests {
    use super::*;

    fn bytes(ins: &[u32]) -> Vec<u8> {
        ins.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    // STR X27, STP X21/X22, STP X19/X20, SUB SP,SP,#32.
    // Non-contiguous groups have separate opcodes. Each pair is consecutive.
    const SAVES: [(u32, u32, u8); 5] = [
        (12, 32, 27),
        (16, 16, 21),
        (16, 24, 22),
        (20, 0, 19),
        (20, 8, 20),
    ];
    const META: [Meta; 3] = [
        Meta::Push { at: 4, upward: 16 },
        Meta::Define {
            at: 8,
            upward: 16,
            downward: 48,
        },
        Meta::Alloc { at: 24, bytes: 32 },
    ];
    const CODE: [u32; 13] = [
        STP_FP_LR, MOV_FP_SP, 0xf81f0ffb, 0xa9bf5bf5, 0xa9bf53f3, 0xd10083ff, 0x94000000,
        0x910083ff, 0xa8c153f3, 0xa8c15bf5, 0xf84107fb, LDP_FP_LR, RET_LR,
    ];
    const RAW: [u8; 12] = [
        2, 0xcc, 1, 0xcc, 0x81, 0xd5, 1, 0xe1, 0x81, 0xff, 0xff, 0xff,
    ];

    #[test]
    fn terminal_trap_requires_the_exact_cranelift_site_and_a_valid_return() {
        let frame = SavedRegisters::from_metadata(&META, &SAVES).unwrap();
        let mut code = CODE.to_vec();
        let site = Some((code.len() * 4) as u32);
        code.push(0xc11f);
        assert!(frame
            .verify_compiled(&bytes(&code), &RAW, &[], site)
            .is_ok());
        assert!(frame
            .verify_compiled(&bytes(&code), &RAW, &[], None)
            .is_err());
        assert!(frame
            .verify_compiled(&bytes(&code), &RAW, &[], Some(4))
            .is_err());
        code[12] = 0xd503201f;
        assert!(frame
            .verify_compiled(&bytes(&code), &RAW, &[], site)
            .is_err());
        code[12] = RET_LR;
        code[13] = 0xd503201f;
        assert!(frame
            .verify_compiled(&bytes(&code), &RAW, &[], site)
            .is_err());
    }

    #[test]
    fn multiple_saves_with_fixed_stack_emit_exact_partial_unwind_codes() {
        let frame = SavedRegisters::from_metadata(&META, &SAVES).unwrap();
        let data = frame.verify(&bytes(&CODE), &RAW, &[]).unwrap();
        assert_eq!(
            u32::from_le_bytes(data[..4].try_into().unwrap()),
            13 | (1 << 22) | (5 << 27)
        );
        assert_eq!(
            u32::from_le_bytes(data[4..8].try_into().unwrap()),
            7 | (10 << 22)
        );
        assert_eq!(
            &data[8..],
            &[
                2, 0xcc, 1, 0xcc, 0x81, 0xd5, 1, 0xe1, 0x81, 0xe4, 2, 0xcc, 1, 0xcc, 0x81, 0xd5, 1,
                0x81, 0xe4, 0xe3,
            ]
        );
        let mut two = CODE.to_vec();
        two.extend_from_slice(&CODE[7..]);
        let data = frame.verify(&bytes(&two), &RAW, &[]).unwrap();
        assert_eq!(
            u32::from_le_bytes(data[8..12].try_into().unwrap()),
            13 | (10 << 22)
        );

        for _ in 0..30 {
            two.extend_from_slice(&CODE[7..]);
        }
        let extended = frame.verify(&bytes(&two), &RAW, &[]).unwrap();
        assert_eq!(
            u32::from_le_bytes(extended[..4].try_into().unwrap()),
            two.len() as u32
        );
        assert_eq!(
            u32::from_le_bytes(extended[4..8].try_into().unwrap()),
            32 | (5 << 16)
        );
        assert_eq!(
            u32::from_le_bytes(extended[8..12].try_into().unwrap()),
            7 | (10 << 22)
        );
    }

    #[test]
    fn rejects_inconsistent_metadata_instructions_and_skipped_restores() {
        let frame = SavedRegisters::from_metadata(&META, &SAVES).unwrap();
        for (index, value) in [
            (0, (12, 32, 29)),
            (1, (16, 16, 20)),
            (2, (16, 24, 23)),
            (3, (20, 0, 21)),
            (4, (24, 8, 20)),
            (4, (20, 16, 20)),
        ] {
            let mut changed = SAVES;
            changed[index] = value;
            assert!(SavedRegisters::from_metadata(&META, &changed).is_err());
        }
        for index in [0, 1, 2, 3, 4, 5, 7, 8, 9, 10, 11, 12] {
            let mut changed = CODE;
            changed[index] ^= 1;
            assert!(frame.verify(&bytes(&changed), &RAW, &[]).is_err());
        }
        for index in 0..RAW.len() {
            let mut changed = RAW;
            changed[index] ^= 1;
            assert!(frame.verify(&bytes(&CODE), &changed, &[]).is_err());
        }
        for invalid in [0x14000002, 0x17ffffff, 0xd10043ff, 0xd61f0000, MOV_FP_SP] {
            let mut changed = CODE;
            changed[6] = invalid;
            assert!(frame.verify(&bytes(&changed), &RAW, &[]).is_err());
        }
        assert!(frame.verify(&bytes(&CODE), &RAW, &[12]).is_err());
    }

    #[test]
    fn integer_save_and_aggregate_frame_boundaries() {
        let mut meta = META;
        meta[1] = Meta::Define {
            at: 8,
            upward: 16,
            downward: 16,
        };
        let one = SavedRegisters::from_metadata(&meta[..2], &[(12, 0, 19)]).unwrap();
        let code = [
            STP_FP_LR, MOV_FP_SP, 0xf81f0ff3, 0xf84107f3, LDP_FP_LR, RET_LR,
        ];
        assert!(one
            .verify(&bytes(&code), &[0xd4, 1, 0xe1, 0x81], &[])
            .is_ok());
        assert!(SavedRegisters::from_metadata(&meta[..2], &[(12, 0, 18)]).is_err());
        assert!(SavedRegisters::from_metadata(&meta[..2], &[]).is_err());
        assert!(SavedRegisters::from_metadata(&meta[..2], &[(12, 0, 19); 11]).is_err());
        let all = [
            (12, 64, 27),
            (12, 72, 28),
            (16, 48, 25),
            (16, 56, 26),
            (20, 32, 23),
            (20, 40, 24),
            (24, 16, 21),
            (24, 24, 22),
            (28, 0, 19),
            (28, 8, 20),
        ];
        meta[1] = Meta::Define {
            at: 8,
            upward: 16,
            downward: 80,
        };
        meta[2] = Meta::Alloc {
            at: 32,
            bytes: 1952,
        };
        assert!(SavedRegisters::from_metadata(&meta, &all).is_ok());
        for (at, size) in [(32, 0), (32, 17), (32, 1968), (32, u32::MAX), (28, 16)] {
            meta[2] = Meta::Alloc { at, bytes: size };
            assert!(SavedRegisters::from_metadata(&meta, &all).is_err());
        }
    }
}
