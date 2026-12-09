//! LIR Subsystem
//!
//! Low-level Intermediate Representation engine for ChimeraOS.
//!
//! Responsibilities:
//! - deterministic execution model
//! - verifiable instruction pipelines
//! - cost accounting
//! - hashing for integrity validation
//!
//! Designed for algorithmic subsystems (math, physics, signal processing).

use chimera_core::primitives::{Hash, Nonce, OpCost};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use blake3::Hasher;

use crate::SubsystemError;

/// Cost of one relative instruction unit, expressed in nanoseconds.
pub const NANOSECONDS_PER_UNIT: f64 = 1.0;

/// Upper bound on instructions generated from a single input buffer.
pub const MAX_PROGRAM_INSTRUCTIONS: usize = 4096;

/// LIR subsystem errors
#[derive(Debug, Error)]
pub enum LirError {

    #[error("program contains no instructions")]
    EmptyProgram,

    #[error("invalid opcode encountered")]
    InvalidOpcode,

    #[error("operand mismatch")]
    OperandMismatch,

    #[error("cost overflow")]
    CostOverflow,

    #[error("hash mismatch")]
    HashMismatch,
}



/// Core instruction opcodes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Opcode {

    /// Arithmetic
    Add,
    Sub,
    Mul,
    Div,

    /// Linear algebra
    Dot,
    MatMul,

    /// Signal processing
    FFT,
    IFFT,

    /// Control
    Load,
    Store,

    /// Placeholder for subsystem extensions
    Custom(u16),
}



/// Instruction structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LirInstruction {

    pub opcode: Opcode,

    /// operands stored as generic register indices / values
    pub operands: Vec<u64>,
}



/// LIR program container
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LirProgram {

    /// deterministic nonce for reproducibility
    pub nonce: Nonce,

    /// instruction stream
    pub instructions: Vec<LirInstruction>,
}



/// Execution statistics
#[derive(Debug, Clone)]
pub struct LirStats {

    pub instruction_count: usize,
    pub total_cost: OpCost,
}



impl LirInstruction {

    /// Relative execution cost of this instruction, in cost units.
    pub fn units(&self) -> u64 {
        match self.opcode {

            Opcode::Add | Opcode::Sub => 1,
            Opcode::Mul => 2,
            Opcode::Div => 4,

            Opcode::Dot => 6,
            Opcode::MatMul => 20,

            Opcode::FFT | Opcode::IFFT => 50,

            Opcode::Load | Opcode::Store => 2,

            Opcode::Custom(_) => 5,
        }
    }

    /// Estimate cost of instruction.
    ///
    /// The model only accounts for compute time; LIR execution is assumed to
    /// consume no energy and no money.
    pub fn cost(&self) -> OpCost {
        OpCost::new(0.0, self.units() as f64 * NANOSECONDS_PER_UNIT * 1e-9, 0.0)
    }
}



impl LirProgram {

    /// Compute deterministic program hash
    pub fn compute_hash(&self) -> Hash {

        let mut hasher = Hasher::new();

        hasher.update(&self.nonce.0.to_le_bytes());

        for inst in &self.instructions {

            match inst.opcode {

                Opcode::Add => { hasher.update(&[0]); }
                Opcode::Sub => { hasher.update(&[1]); }
                Opcode::Mul => { hasher.update(&[2]); }
                Opcode::Div => { hasher.update(&[3]); }

                Opcode::Dot => { hasher.update(&[4]); }
                Opcode::MatMul => { hasher.update(&[5]); }

                Opcode::FFT => { hasher.update(&[6]); }
                Opcode::IFFT => { hasher.update(&[7]); }

                Opcode::Load => { hasher.update(&[8]); }
                Opcode::Store => { hasher.update(&[9]); }

                Opcode::Custom(id) => {
                    hasher.update(&[10]);
                    hasher.update(&id.to_le_bytes());
                }
            }

            for op in &inst.operands {
                hasher.update(&op.to_le_bytes());
            }
        }

        Hash(*hasher.finalize().as_bytes())
    }

    /// Calculate total cost of program
    pub fn cost(&self) -> Result<OpCost, LirError> {

        let mut total: u64 = 0;

        for inst in &self.instructions {

            total = total
                .checked_add(inst.units())
                .ok_or(LirError::CostOverflow)?;
        }

        Ok(OpCost::new(0.0, total as f64 * NANOSECONDS_PER_UNIT * 1e-9, 0.0))
    }

    /// Validate program integrity
    pub fn validate(&self) -> Result<(), LirError> {

        if self.instructions.is_empty() {
            return Err(LirError::EmptyProgram);
        }

        for inst in &self.instructions {

            if inst.operands.len() > 8 {
                return Err(LirError::OperandMismatch);
            }
        }

        Ok(())
    }

    /// Collect runtime statistics
    pub fn stats(&self) -> Result<LirStats, LirError> {

        Ok(LirStats {

            instruction_count: self.instructions.len(),
            total_cost: self.cost()?,

        })
    }
}



/// Simple program builder
pub struct LirBuilder {

    nonce: Nonce,
    instructions: Vec<LirInstruction>,
}



impl LirBuilder {

    pub fn new(nonce: Nonce) -> Self {

        Self {
            nonce,
            instructions: Vec::new(),
        }
    }

    pub fn push(mut self, opcode: Opcode, operands: Vec<u64>) -> Self {

        self.instructions.push(LirInstruction {
            opcode,
            operands,
        });

        self
    }

    pub fn build(self) -> LirProgram {

        LirProgram {
            nonce: self.nonce,
            instructions: self.instructions,
        }
    }
}



/// Execution engine for LIR programs.
///
/// Execution is deterministic: the same input always produces the same
/// program and therefore the same integrity hash.
#[derive(Debug, Default)]
pub struct LirEngine;

impl LirEngine {

    pub fn new() -> Self {
        Self
    }

    /// Execute the program derived from `input` and return its integrity hash.
    pub async fn execute(&self, input: &[u8]) -> Result<Hash, SubsystemError> {
        let program = program_from_bytes(input);

        self.execute_program(&program)
            .map_err(|e| SubsystemError::LirExecutionFailed(e.to_string()))
    }

    /// Validate, cost and hash an explicit program.
    pub fn execute_program(&self, program: &LirProgram) -> Result<Hash, LirError> {

        program.validate()?;

        // Cost accounting is mandatory: an overflowing program is rejected.
        let _cost = program.cost()?;

        Ok(program.compute_hash())
    }
}



/// Derive a deterministic LIR program from an input buffer.
///
/// Each byte becomes one instruction; the nonce is taken from the first eight
/// bytes. Inputs shorter than eight bytes use the available bytes as a
/// little-endian prefix. An empty input yields a single `Load` so that every
/// input has a well-defined program.
pub fn program_from_bytes(input: &[u8]) -> LirProgram {

    let nonce = {
        let mut buf = [0u8; 8];
        let n = input.len().min(8);
        buf[..n].copy_from_slice(&input[..n]);
        Nonce(u64::from_le_bytes(buf))
    };

    let mut builder = LirBuilder::new(nonce);

    if input.is_empty() {
        return builder.push(Opcode::Load, vec![0]).build();
    }

    for (index, byte) in input.iter().take(MAX_PROGRAM_INSTRUCTIONS).enumerate() {
        builder = builder.push(opcode_from_byte(*byte), vec![index as u64]);
    }

    builder.build()
}

/// Map one input byte onto an opcode in a stable, total way.
fn opcode_from_byte(byte: u8) -> Opcode {
    match byte % 11 {
        0 => Opcode::Add,
        1 => Opcode::Sub,
        2 => Opcode::Mul,
        3 => Opcode::Div,
        4 => Opcode::Dot,
        5 => Opcode::MatMul,
        6 => Opcode::FFT,
        7 => Opcode::IFFT,
        8 => Opcode::Load,
        9 => Opcode::Store,
        _ => Opcode::Custom(byte as u16),
    }
}



#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn test_program_hash_is_deterministic() {

        let program = LirBuilder::new(Nonce(42))
            .push(Opcode::Add, vec![1, 2])
            .push(Opcode::Mul, vec![3])
            .build();

        assert_eq!(program.compute_hash().0, program.compute_hash().0);
    }

    #[test]
    fn test_program_hash_depends_on_nonce() {

        let a = LirBuilder::new(Nonce(1)).push(Opcode::Add, vec![0]).build();
        let b = LirBuilder::new(Nonce(2)).push(Opcode::Add, vec![0]).build();

        assert_ne!(a.compute_hash().0, b.compute_hash().0);
    }

    #[test]
    fn test_empty_program_is_rejected() {

        let program = LirBuilder::new(Nonce(0)).build();

        assert!(matches!(program.validate(), Err(LirError::EmptyProgram)));
    }

    #[test]
    fn test_cost_uses_seconds_field() {

        let program = LirBuilder::new(Nonce(0))
            .push(Opcode::Add, vec![0])
            .push(Opcode::MatMul, vec![0])
            .build();

        let cost = program.cost().unwrap();

        // 1 + 20 units at 1ns each.
        assert!((cost.seconds - 21e-9).abs() < f64::EPSILON);
        assert_eq!(cost.joules, 0.0);
        assert_eq!(cost.dollars, 0.0);
    }

    #[tokio::test]
    async fn test_engine_execution_is_deterministic() {

        let engine = LirEngine::new();

        let first = engine.execute(b"chimera-lir").await.unwrap();
        let second = engine.execute(b"chimera-lir").await.unwrap();

        assert_eq!(first.0, second.0);
    }

    #[tokio::test]
    async fn test_engine_handles_empty_input() {

        let engine = LirEngine::new();

        assert!(engine.execute(b"").await.is_ok());
    }
}
