// Minimal x64 emitter with forward/backward rel32 labels for code caves.

pub struct Asm {
    pub b: Vec<u8>,
    pub base: usize,
    fix: Vec<(usize, usize)>,
    labels: Vec<usize>,
}

impl Asm {
    pub fn new(base: usize) -> Self {
        Self {
            b: Vec::new(),
            base,
            fix: Vec::new(),
            labels: Vec::new(),
        }
    }

    pub fn bytes(&mut self, v: &[u8]) {
        self.b.extend_from_slice(v);
    }

    pub fn imm32(&mut self, v: u32) {
        self.b.extend_from_slice(&v.to_le_bytes());
    }

    pub fn imm64(&mut self, v: u64) {
        self.b.extend_from_slice(&v.to_le_bytes());
    }

    pub fn label(&mut self) -> usize {
        self.labels.push(usize::MAX);
        self.labels.len() - 1
    }

    pub fn bind(&mut self, l: usize) {
        self.labels[l] = self.b.len();
    }

    pub fn rel(&mut self, l: usize) {
        self.fix.push((self.b.len(), l));
        self.imm32(0);
    }

    /// rel32 to an absolute address, measured from the end of the instruction
    /// (`extra` = bytes after the 4-byte displacement).
    pub fn rel_abs(&mut self, target: usize, extra: usize) {
        let next = self.base + self.b.len() + 4 + extra;
        let diff = (target as i64 - next as i64) as i32;
        self.imm32(diff as u32);
    }

    /// `mov rax, fn; call rax`
    pub fn call_abs(&mut self, func: usize) {
        self.bytes(&[0x48, 0xB8]);
        self.imm64(func as u64);
        self.bytes(&[0xFF, 0xD0]);
    }

    pub fn finish(&mut self) -> bool {
        for &(pos, l) in &self.fix {
            let target = self.labels[l];
            if target == usize::MAX {
                return false;
            }
            let r = (target as i64 - (pos as i64 + 4)) as i32;
            self.b[pos..pos + 4].copy_from_slice(&r.to_le_bytes());
        }
        true
    }
}
