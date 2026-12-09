//! Wasmtime module system initialization.
//! Secure execution environment for dynamic mining strategies.

use chimera_core::primitives::{Hash, Nonce, OpCost};
use crate::{CellError, CellConfig};
use wasmtime::{Module, Store, Instance};
use std::sync::Mutex;
use std::time::Instant;

/// Represents a single WASM sandbox instance.
/// Each sandbox isolates a mining strategy for secure execution.
pub struct WasmSandbox {
    engine: wasmtime::Engine,
    module: Module,
    config: CellConfig,
    last_op_cost: Mutex<OpCost>,
    execution_count: u64,
}

impl WasmSandbox {
    /// Initialize a new WASM sandbox with the given module bytes.
    ///
    /// The sandbox owns its engine so that fuel-based execution limits are
    /// always enabled, regardless of what the caller would otherwise provide.
    pub fn new(
        module_bytes: &[u8],
        config: &CellConfig,
    ) -> Result<Self, CellError> {
        let engine = build_engine(config)?;

        let module = Module::from_binary(&engine, module_bytes)
            .map_err(|e| CellError::ModuleLoadFailed(e.to_string()))?;

        // Validate module exports (must have 'compute_hash' function)
        let has_compute = module.exports().any(|e| e.name() == "compute_hash");

        if !has_compute {
            return Err(CellError::InvalidSignature(
                "Module must export 'compute_hash' function".to_string()
            ));
        }

        Ok(Self {
            engine,
            module,
            config: config.clone(),
            last_op_cost: Mutex::new(OpCost::default()),
            execution_count: 0,
        })
    }

    /// Execute the mining strategy with given nonce and data.
    /// Target: <100ns latency per execution.
    pub async fn execute(&self, nonce: Nonce, _data: &[u8]) -> Result<Hash, CellError> {
        let start = Instant::now();
        
        let mut store = Store::new(&self.engine, ());

        // Set fuel for execution timeout (prevents infinite loops)
        store.add_fuel(self.config.execution_timeout_ms * 1000)
            .map_err(|e| CellError::ExecutionTimeout(e.to_string()))?;

        // The engine is built with async support, so instantiation and calls
        // must use the async APIs.
        let instance = Instance::new_async(&mut store, &self.module, &[])
            .await
            .map_err(|e| CellError::InitializationFailed(e.to_string()))?;

        let compute_func = instance
            .get_func(&mut store, "compute_hash")
            .ok_or_else(|| CellError::InvalidSignature("compute_hash not found".to_string()))?;

        // Prepare input: nonce (i64) + data pointer/length
        // Simplified for Phase 1: pass nonce as i64, data as linear memory
        let nonce_val = wasmtime::Val::I64(nonce.0 as i64);
        
        let mut results = [wasmtime::Val::I32(0)];
        
        compute_func
            .call_async(&mut store, &[nonce_val], &mut results)
            .await
            .map_err(|e| CellError::ExecutionTimeout(e.to_string()))?;

        let elapsed = start.elapsed();
        
        // Record operation cost for optimization metrics
        let op_cost = OpCost {
            joules: elapsed.as_secs_f64() * 0.001, // Estimate
            seconds: elapsed.as_secs_f64(),
            dollars: elapsed.as_secs_f64() * 0.0001,
        };

        *self
            .last_op_cost
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = op_cost;

        // Convert result to Hash (simplified for Phase 1)
        let hash_bytes = [results[0].i32().unwrap_or(0) as u8; 32];
        
        Ok(Hash(hash_bytes))
    }

    /// Get the cost of the last operation for telemetry.
    pub fn get_last_op_cost(&self) -> OpCost {
        *self
            .last_op_cost
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    /// Get execution count for load balancing.
    pub fn get_execution_count(&self) -> u64 {
        self.execution_count
    }

    /// Validate module signature against security requirements.
    pub fn validate_security(&self) -> Result<(), CellError> {
        // Phase 3: Add comprehensive security validation
        // - Check for forbidden imports
        // - Verify memory access patterns
        // - Validate instruction set usage
        Ok(())
    }
}

/// Build an engine pre-configured for sandboxed, fuel-limited execution.
pub fn build_engine(config: &CellConfig) -> Result<wasmtime::Engine, CellError> {
    let mut engine_config = wasmtime::Config::new();
    engine_config
        .wasm_reference_types(true)
        .wasm_multi_value(true)
        .async_support(true)
        .consume_fuel(true)
        .max_wasm_stack(1024 * 1024); // 1MB stack limit

    if config.sandbox_isolation {
        engine_config
            .cranelift_opt_level(wasmtime::OptLevel::Speed)
            .wasm_simd(true);
    }

    wasmtime::Engine::new(&engine_config)
        .map_err(|e| CellError::InitializationFailed(e.to_string()))
}

/// WASM module template for mining strategies.
/// This is what the Alchemist generates and loads into cells.
pub const MINING_MODULE_TEMPLATE: &str = r#"
(module
    (func (export "compute_hash") (param $nonce i64) (result i32)
        ;; Simplified hash computation placeholder
        ;; Real implementation would call imported crypto functions
        i32.const 42
    )
    
    (memory (export "memory") 1)
    
    (func (export "init")
        ;; Initialization routine
    )
)
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use chimera_core::primitives::Nonce;

    #[tokio::test]
    async fn test_sandbox_initialization() {
        let config = CellConfig::default();

        // Use template module for testing
        let module_bytes = wat::parse_str(MINING_MODULE_TEMPLATE).unwrap();

        let sandbox = WasmSandbox::new(&module_bytes, &config);
        assert!(sandbox.is_ok());
    }

    #[tokio::test]
    async fn test_sandbox_execution() {
        let config = CellConfig::default();
        let module_bytes = wat::parse_str(MINING_MODULE_TEMPLATE).unwrap();

        let sandbox = WasmSandbox::new(&module_bytes, &config).unwrap();
        let nonce = Nonce(12345);
        let data = b"test_data";
        
        let result = sandbox.execute(nonce, data).await;
        assert!(result.is_ok(), "execution failed: {:?}", result.err());
    }
}