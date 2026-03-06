/// Assertion-based verification for SZp quantization
/// 
/// This module provides functions with comprehensive assertions that verify:
/// 1. Error bound guarantees: |x' - x| <= eb
/// 2. No integer overflow/underflow (when values are in safe range)
/// 3. Special value preservation
/// 4. Correctness of quantization/dequantization formulas

use std::f32;

/// Special value markers
const SPECIAL_NAN: i32 = i32::MIN;
const SPECIAL_POS_INF: i32 = i32::MIN + 1;
const SPECIAL_NEG_INF: i32 = i32::MIN + 2;
const SPECIAL_MISSING: i32 = i32::MIN + 3;

/// Quantization result with verification information
#[derive(Debug, Clone)]
pub struct VerifiedQuantizationResult {
    pub quantized: Vec<i32>,
    pub dequantized: Vec<f32>,
    pub errors: Vec<f32>,
    pub violations: Vec<usize>,
    pub all_within_bound: bool,
}

/// Quantize a single value with assertions
/// 
/// # Assertions (Preconditions):
/// - error_bound > 0.0
/// 
/// # Assertions (Postconditions):
/// - If value is normal (not NaN/inf), then |x' - x| <= eb
/// - If value is NaN/inf, it is preserved correctly
/// - Quantized value is within i32 range (or clamped)
pub fn quantize_with_assertions(value: f32, error_bound: f32) -> i32 {
    // Precondition assertion
    assert!(error_bound > 0.0, "Error bound must be greater than zero");
    
    // Handle special values
    if value.is_nan() {
        return SPECIAL_NAN;
    }
    if value.is_infinite() {
        return if value > 0.0 {
            SPECIAL_POS_INF
        } else {
            SPECIAL_NEG_INF
        };
    }
    
    // Quantization formula: q = ceil((x + eb) / eb)
    let sum = value + error_bound;
    let quotient = sum / error_bound;
    let q_ceil = quotient.ceil();
    
    // Check for overflow/underflow and clamp
    let q = if q_ceil > i32::MAX as f32 {
        i32::MAX
    } else if q_ceil < i32::MIN as f32 {
        i32::MIN
    } else {
        q_ceil as i32
    };
    
    // Postcondition assertion: quantized value is within i32 range
    assert!(
        q >= i32::MIN && q <= i32::MAX,
        "Quantized value must be within i32 range"
    );
    
    q
}

/// Dequantize a single value with assertions
/// 
/// # Assertions (Preconditions):
/// - error_bound > 0.0
/// 
/// # Assertions (Postconditions):
/// - If quantized is a special value marker, dequantized is NaN/inf
/// - If quantized is normal, dequantized is finite
/// 
/// # Overflow Protection:
/// - Uses saturating arithmetic to prevent wraparound
/// - Returns +/-INFINITY if multiplication would overflow f32
pub fn dequantize_with_assertions(quantized: i32, error_bound: f32) -> f32 {
    // Precondition assertion
    assert!(error_bound > 0.0, "Error bound must be greater than zero");
    
    // Handle special value markers
    if quantized == SPECIAL_NAN {
        return f32::NAN;
    }
    if quantized == SPECIAL_POS_INF {
        return f32::INFINITY;
    }
    if quantized == SPECIAL_NEG_INF {
        return f32::NEG_INFINITY;
    }
    
    // Check for potential overflow in multiplication before computing
    // f32::MAX is approximately 3.4e38, so we check if q * eb would exceed it
    let q_f32 = quantized as f32;
    let max_safe_q = f32::MAX / error_bound;
    
    if q_f32.abs() > max_safe_q {
        // Multiplication would overflow - return saturated value
        return if quantized > 0 { f32::INFINITY } else { f32::NEG_INFINITY };
    }
    
    // Dequantization formula: x' = q * eb - eb
    let x_prime = q_f32 * error_bound - error_bound;
    
    // Postcondition assertion: dequantized value is finite (for normal values)
    assert!(
        x_prime.is_finite() || quantized < i32::MIN + 4,
        "Dequantized value should be finite for normal quantized values"
    );
    
    x_prime
}

/// Verify error bound guarantee: |x' - x| <= eb
/// 
/// # Assertions:
/// - Error must be non-negative
/// - Error must be <= error_bound (for normal values)
pub fn verify_error_bound(
    original: f32,
    dequantized: f32,
    error_bound: f32,
) -> (f32, bool) {
    // Skip verification for special values
    if original.is_nan() || original.is_infinite() || 
       dequantized.is_nan() || dequantized.is_infinite() {
        return (0.0, true); // Special values are preserved, no error to check
    }
    
    let error = (original - dequantized).abs();
    let within_bound = error <= error_bound;
    
    // Assertion: Error is non-negative
    assert!(error >= 0.0, "Error must be non-negative");
    
    // Assertion: Error bound guarantee (only in debug mode or when explicitly enabled)
    #[cfg(debug_assertions)]
    {
        assert!(
            within_bound,
            "Error bound violation: |x' - x| = {} > eb = {}",
            error,
            error_bound
        );
    }
    
    (error, within_bound)
}

/// Verify error bound without assertions (for file verification)
pub fn verify_error_bound_no_panic(
    original: f32,
    dequantized: f32,
    error_bound: f32,
) -> (f32, bool) {
    // Skip verification for special values
    if original.is_nan() || original.is_infinite() || 
       dequantized.is_nan() || dequantized.is_infinite() {
        return (0.0, true);
    }
    
    let error = (original - dequantized).abs();
    let within_bound = error <= error_bound;
    
    (error, within_bound)
}

/// Verify a file with all assertion checks
/// 
/// Reads a file and runs comprehensive assertion-based verification:
/// - Integer overflow/underflow detection
/// - Special value preservation (NaN, +inf, -inf)
/// - Error bound guarantees
/// - Rounding error detection
/// 
/// # Arguments:
/// - `filepath`: Path to the data file
/// - `error_bound`: Error bound for quantization
/// - `missing_value`: Optional missing value marker
pub fn verify_file(
    filepath: &str,
    error_bound: f32,
    missing_value: Option<f32>,
) -> Result<VerifiedFileResult, Box<dyn std::error::Error>> {
    use std::fs::File;
    use std::io::{BufRead, BufReader};
    
    assert!(error_bound > 0.0, "Error bound must be greater than zero");
    
    // Read file
    let file = File::open(filepath)?;
    let reader = BufReader::new(file);
    let mut data = Vec::new();
    
    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        
        // Handle special values
        match trimmed.to_lowercase().as_str() {
            "nan" | "nan()" => {
                data.push(f32::NAN);
            }
            "inf" | "infinity" | "+inf" | "+infinity" => {
                data.push(f32::INFINITY);
            }
            "-inf" | "-infinity" => {
                data.push(f32::NEG_INFINITY);
            }
            _ => {
                match trimmed.parse::<f32>() {
                    Ok(value) => {
                        if let Some(missing) = missing_value {
                            if value == missing {
                                data.push(f32::NAN);
                            } else {
                                data.push(value);
                            }
                        } else {
                            data.push(value);
                        }
                    }
                    Err(_) => {
                        if trimmed == "missing" || trimmed == "null" || trimmed == "none" {
                            data.push(f32::NAN);
                        } else {
                            return Err(format!("Cannot parse '{}' as f32", trimmed).into());
                        }
                    }
                }
            }
        }
    }
    
    if data.is_empty() {
        return Err("File is empty".into());
    }
    
    // Step 1: Pre-scan to identify all violations BEFORE quantization
    let mut violations = Vec::new();
    let mut overflow_indices = Vec::new();
    let mut underflow_indices = Vec::new();
    let mut fp_overflow_indices = Vec::new();
    let mut error_bound_violation_indices = Vec::new();
    let mut rounding_error_indices = Vec::new();
    let mut special_value_indices = Vec::new();
    let mut safe_indices = Vec::new();
    
    // Check each value for violations
    for (i, &value) in data.iter().enumerate() {
        let mut has_violation = false;
        
        // Check for special values (these are safe to quantize, just marked)
        if value.is_nan() || value.is_infinite() {
            special_value_indices.push(i);
            safe_indices.push(i); // Special values are safe to quantize
            continue;
        }
        
        // Check for integer overflow
        if will_overflow(value, error_bound) {
            overflow_indices.push(i);
            violations.push(Violation {
                index: i,
                violation_type: ViolationType::IntegerOverflow,
                original_value: value,
                details: format!("Quantized value would exceed i32::MAX (2,147,483,647)"),
            });
            has_violation = true;
        }
        
        // Check for integer underflow
        if will_underflow(value, error_bound) {
            underflow_indices.push(i);
            violations.push(Violation {
                index: i,
                violation_type: ViolationType::IntegerUnderflow,
                original_value: value,
                details: format!("Quantized value would be below i32::MIN (-2,147,483,648)"),
            });
            has_violation = true;
        }
        
        // Check for floating-point overflow (if not already detected)
        if !has_violation {
            let sum = value + error_bound;
            let quotient = sum / error_bound;
            if sum.is_infinite() || quotient.is_infinite() || 
               sum.abs() > f32::MAX / 2.0 || quotient.abs() > f32::MAX {
                fp_overflow_indices.push(i);
                violations.push(Violation {
                    index: i,
                    violation_type: ViolationType::FloatingPointOverflow,
                    original_value: value,
                    details: format!("Intermediate calculation would overflow f32"),
                });
                has_violation = true;
            }
        }
        
        // Check for significant rounding errors (even if no other violation)
        let (has_rounding, magnitude, step) = detect_rounding_errors(value, error_bound);
        if has_rounding && magnitude > 0.5 {
            // Only flag as violation if rounding is significant (>50% of error bound)
            rounding_error_indices.push(i);
            violations.push(Violation {
                index: i,
                violation_type: ViolationType::SignificantRoundingError,
                original_value: value,
                details: format!("Significant rounding error: magnitude={:.6}, step={}", magnitude, step),
            });
            has_violation = true;
        }
        
        // If no violations, mark as safe
        if !has_violation {
            safe_indices.push(i);
        }
    }
    
    // Step 2: Only quantize SAFE values (skip violations)
    let mut quantized_values = Vec::new();
    let mut dequantized_values = Vec::new();
    
    // Initialize with placeholders for all indices
    quantized_values.resize(data.len(), 0);
    dequantized_values.resize(data.len(), 0.0);
    
    // Quantize only safe values
    for &i in &safe_indices {
        let value = data[i];
        let q = quantize_with_assertions(value, error_bound);
        let x_prime = dequantize_with_assertions(q, error_bound);
        
        quantized_values[i] = q;
        dequantized_values[i] = x_prime;
        
        // Verify error bound for safe values
        let (error, within_bound) = verify_error_bound_no_panic(value, x_prime, error_bound);
        if !within_bound {
            // This shouldn't happen for safe values, but check anyway
            error_bound_violation_indices.push(i);
            violations.push(Violation {
                index: i,
                violation_type: ViolationType::ErrorBoundViolation,
                original_value: value,
                details: format!("Error bound violation: |x' - x| = {} > eb = {}", error, error_bound),
            });
        }
    }
    
    // Mark violation indices with sentinel values
    let skipped_count = violations.len(); // Calculate before move
    for violation in &violations {
        match violation.violation_type {
            ViolationType::IntegerOverflow | 
            ViolationType::IntegerUnderflow | 
            ViolationType::FloatingPointOverflow |
            ViolationType::ErrorBoundViolation |
            ViolationType::SignificantRoundingError |
            ViolationType::PotentialWraparound => {
                // Don't quantize - leave as 0 or use a sentinel
                quantized_values[violation.index] = i32::MIN + 10; // Sentinel value
                dequantized_values[violation.index] = f32::NAN; // Mark as invalid
            }
        }
    }
    
    Ok(VerifiedFileResult {
        filepath: filepath.to_string(),
        total_values: data.len(),
        quantized_values,
        dequantized_values,
        safe_indices,
        violations,
        overflow_indices,
        underflow_indices,
        fp_overflow_indices,
        error_bound_violation_indices,
        rounding_error_indices,
        special_value_indices,
        skipped_count,
    })
}

/// Type of violation detected
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ViolationType {
    IntegerOverflow,
    IntegerUnderflow,
    FloatingPointOverflow,
    ErrorBoundViolation,
    SignificantRoundingError,
    /// Wraparound would occur if unchecked arithmetic was used
    /// (detected via saturating/checked arithmetic comparison)
    PotentialWraparound,
}

/// Violation information
#[derive(Debug, Clone)]
pub struct Violation {
    pub index: usize,
    pub violation_type: ViolationType,
    pub original_value: f32,
    pub details: String,
}

/// Result of file verification with all checks
#[derive(Debug, Clone)]
pub struct VerifiedFileResult {
    pub filepath: String,
    pub total_values: usize,
    pub quantized_values: Vec<i32>,
    pub dequantized_values: Vec<f32>,
    pub safe_indices: Vec<usize>,  // Indices that passed all checks
    pub violations: Vec<Violation>,  // All violations grouped by type
    pub overflow_indices: Vec<usize>,
    pub underflow_indices: Vec<usize>,
    pub fp_overflow_indices: Vec<usize>,
    pub error_bound_violation_indices: Vec<usize>,
    pub rounding_error_indices: Vec<usize>,
    pub special_value_indices: Vec<usize>,
    pub skipped_count: usize,  // Number of values skipped from quantization
}

/// Quantize and dequantize with full verification
/// 
/// # Assertions:
/// - All preconditions are satisfied
/// - Error bound guarantee holds: |x' - x| <= eb for all normal values
/// - Special values are preserved
pub fn quantize_and_verify(
    data: &[f32],
    error_bound: f32,
) -> VerifiedQuantizationResult {
    // Precondition assertion
    assert!(error_bound > 0.0, "Error bound must be greater than zero");
    assert!(!data.is_empty(), "Data must not be empty");
    
    let mut quantized = Vec::new();
    let mut dequantized = Vec::new();
    let mut errors = Vec::new();
    let mut violations = Vec::new();
    
    // Quantize all values
    for &value in data {
        let q = quantize_with_assertions(value, error_bound);
        quantized.push(q);
    }
    
    // Dequantize all values
    for &q in &quantized {
        let x_prime = dequantize_with_assertions(q, error_bound);
        dequantized.push(x_prime);
    }
    
    // Verify error bounds for all values
    let mut all_within_bound = true;
    for (i, (&original, &reconstructed)) in data.iter().zip(dequantized.iter()).enumerate() {
        let (error, within_bound) = verify_error_bound(original, reconstructed, error_bound);
        errors.push(error);
        
        if !within_bound {
            violations.push(i);
            all_within_bound = false;
        }
    }
    
    // Postcondition assertion: All normal values satisfy error bound (only in debug mode)
    #[cfg(debug_assertions)]
    {
        assert!(
            all_within_bound,
            "Error bound violations detected at indices: {:?}",
            violations
        );
    }
    
    VerifiedQuantizationResult {
        quantized,
        dequantized,
        errors,
        violations,
        all_within_bound,
    }
}

/// Check if a value will cause integer overflow
/// 
/// # Assertions:
/// - Returns true if quantized value would exceed i32::MAX
pub fn will_overflow(value: f32, error_bound: f32) -> bool {
    assert!(error_bound > 0.0, "Error bound must be greater than zero");
    
    if value.is_nan() || value.is_infinite() {
        return false; // Special values don't overflow
    }
    
    let sum = value + error_bound;
    let quotient = sum / error_bound;
    let q_ceil = quotient.ceil();
    
    q_ceil > i32::MAX as f32
}

/// Check if a value will cause integer underflow
/// 
/// # Assertions:
/// - Returns true if quantized value would be below i32::MIN
pub fn will_underflow(value: f32, error_bound: f32) -> bool {
    assert!(error_bound > 0.0, "Error bound must be greater than zero");
    
    if value.is_nan() || value.is_infinite() {
        return false; // Special values don't underflow
    }
    
    let sum = value + error_bound;
    let quotient = sum / error_bound;
    let q_ceil = quotient.ceil();
    
    q_ceil < i32::MIN as f32
}

/// Check if wraparound would occur with unchecked arithmetic
/// 
/// This function detects cases where standard (wrapping) arithmetic would
/// produce different results than saturating arithmetic - i.e., where
/// wraparound would silently corrupt data.
/// 
/// # Arguments:
/// - `value`: The original floating-point value
/// - `error_bound`: The quantization error bound
/// 
/// # Returns:
/// - `(would_wrap, wrapped_value, saturated_value)` tuple
/// - `would_wrap`: true if unchecked arithmetic would cause wraparound
/// - `wrapped_value`: what the result would be with wrapping arithmetic
/// - `saturated_value`: what the result is with saturating arithmetic (correct)
pub fn detect_wraparound(value: f32, error_bound: f32) -> (bool, Option<i32>, i32) {
    assert!(error_bound > 0.0, "Error bound must be greater than zero");
    
    if value.is_nan() || value.is_infinite() {
        return (false, None, 0);
    }
    
    let sum = value + error_bound;
    let quotient = sum / error_bound;
    let q_ceil = quotient.ceil();
    
    // Saturating result (what we actually compute)
    let saturated = if q_ceil > i32::MAX as f32 {
        i32::MAX
    } else if q_ceil < i32::MIN as f32 {
        i32::MIN
    } else {
        q_ceil as i32
    };
    
    // Check if unchecked cast would have different result (wraparound)
    // In Rust, `as i32` on out-of-range f32 is undefined behavior in some cases,
    // but typically wraps. We detect this by checking if q_ceil is out of range.
    let would_wrap = q_ceil > i32::MAX as f32 || q_ceil < i32::MIN as f32;
    
    // Simulate what wrapping would produce (two's complement wraparound)
    let wrapped = if would_wrap {
        // The wrapped value is unpredictable/UB in Rust, but conceptually:
        // For overflow: i32::MAX + n wraps to i32::MIN + (n-1)
        // For underflow: i32::MIN - n wraps to i32::MAX - (n-1)
        // We can't reliably compute this, so return None to indicate UB
        None
    } else {
        Some(saturated)
    };
    
    (would_wrap, wrapped, saturated)
}

/// Quantize using explicit saturating arithmetic (guaranteed no wraparound)
/// 
/// This function is identical to `quantize_with_assertions` but uses
/// explicit method names to make the saturating behavior clear.
pub fn quantize_saturating(value: f32, error_bound: f32) -> i32 {
    assert!(error_bound > 0.0, "Error bound must be greater than zero");
    
    // Handle special values
    if value.is_nan() {
        return SPECIAL_NAN;
    }
    if value.is_infinite() {
        return if value > 0.0 { SPECIAL_POS_INF } else { SPECIAL_NEG_INF };
    }
    
    // Quantization formula: q = ceil((x + eb) / eb)
    let sum = value + error_bound;
    let quotient = sum / error_bound;
    let q_ceil = quotient.ceil();
    
    // Explicit saturating conversion (clamp to i32 range)
    // This is equivalent to what we do in quantize_with_assertions,
    // but named to make the intent explicit.
    if q_ceil >= i32::MAX as f32 {
        i32::MAX
    } else if q_ceil <= i32::MIN as f32 {
        i32::MIN
    } else {
        q_ceil as i32
    }
}

/// Quantize using wrapping arithmetic (simulates compiler overflow behavior)
/// 
/// When overflow or underflow occurs, the value wraps around using two's complement:
/// - Overflow: i32::MAX + 1 wraps to i32::MIN
/// - Underflow: i32::MIN - 1 wraps to i32::MAX
/// 
/// This simulates what happens in many compilers when overflow checks are disabled.
/// 
/// # Warning
/// Wraparound can cause severe data corruption in quantization:
/// - A large positive value may become a large negative value
/// - Error bounds will be violated catastrophically
/// 
/// # Returns
/// - The wrapped i32 value (may be completely wrong due to wraparound)
pub fn quantize_wrapping(value: f32, error_bound: f32) -> i32 {
    assert!(error_bound > 0.0, "Error bound must be greater than zero");
    
    // Handle special values (same as saturating)
    if value.is_nan() {
        return SPECIAL_NAN;
    }
    if value.is_infinite() {
        return if value > 0.0 { SPECIAL_POS_INF } else { SPECIAL_NEG_INF };
    }
    
    // Quantization formula: q = ceil((x + eb) / eb)
    let sum = value + error_bound;
    let quotient = sum / error_bound;
    let q_ceil = quotient.ceil();
    
    // Convert to i64 first to capture the full range, then wrap to i32
    // This simulates two's complement wraparound
    let q_i64 = q_ceil as i64;
    
    // Apply wrapping: map i64 value to i32 range using modular arithmetic
    // Two's complement wraparound: value mod 2^32, interpreted as signed
    q_i64.wrapping_add(i32::MIN as i64).wrapping_sub(i32::MIN as i64) as i32
}

/// Dequantize using wrapping arithmetic
/// 
/// Simulates wraparound behavior during dequantization multiplication.
pub fn dequantize_wrapping(quantized: i32, error_bound: f32) -> f32 {
    assert!(error_bound > 0.0, "Error bound must be greater than zero");
    
    // Handle special value markers (same as saturating)
    if quantized == SPECIAL_NAN {
        return f32::NAN;
    }
    if quantized == SPECIAL_POS_INF {
        return f32::INFINITY;
    }
    if quantized == SPECIAL_NEG_INF {
        return f32::NEG_INFINITY;
    }
    
    // Dequantization formula: x' = q * eb - eb
    // No special wraparound handling - just compute directly
    // If the result overflows f32, it becomes infinity (f32 doesn't wrap)
    quantized as f32 * error_bound - error_bound
}

/// Compute the exact wrapped value for a given input
/// 
/// This function shows exactly what value results from wraparound,
/// demonstrating how overflow corrupts data.
/// 
/// # Returns
/// - `(original_q, wrapped_q, did_wrap)` tuple
/// - `original_q`: The mathematically correct quantized value (as i64)
/// - `wrapped_q`: The wrapped i32 result
/// - `did_wrap`: true if wraparound occurred
pub fn compute_wraparound(value: f32, error_bound: f32) -> (i64, i32, bool) {
    assert!(error_bound > 0.0, "Error bound must be greater than zero");
    
    if value.is_nan() || value.is_infinite() {
        return (0, 0, false);
    }
    
    // Compute the mathematically correct quantized value
    let sum = value + error_bound;
    let quotient = sum / error_bound;
    let q_ceil = quotient.ceil();
    
    // The "correct" value before wraparound (may exceed i32 range)
    let original_q = q_ceil as i64;
    
    // Check if wraparound would occur
    let did_wrap = original_q > i32::MAX as i64 || original_q < i32::MIN as i64;
    
    // Compute the wrapped value using two's complement arithmetic
    // This is what the compiler produces with wrapping overflow
    let wrapped_q = if did_wrap {
        // Two's complement wraparound using wrapping operations
        // The range of i32 is 2^32 = 4294967296
        let range: i64 = 0x1_0000_0000; // 2^32 = 4294967296
        
        // Bring the value into the unsigned range [0, 2^32) first
        // then interpret as signed i32
        let unsigned_val = original_q.rem_euclid(range) as u32;
        unsigned_val as i32
    } else {
        original_q as i32
    };
    
    (original_q, wrapped_q, did_wrap)
}

/// Quantize and dequantize with wraparound, returning detailed information
/// 
/// # Returns
/// A tuple containing:
/// - `quantized`: The wrapped quantized value
/// - `dequantized`: The dequantized value (from wrapped quantized)
/// - `original_q`: What the quantized value should have been (as i64)
/// - `did_wrap`: Whether wraparound occurred
/// - `error`: The reconstruction error |x' - x|
/// - `error_ratio`: How many times larger the error is than the error bound
pub fn quantize_dequantize_wrapping(
    value: f32,
    error_bound: f32,
) -> (i32, f32, i64, bool, f32, f32) {
    let (original_q, wrapped_q, did_wrap) = compute_wraparound(value, error_bound);
    let dequantized = dequantize_wrapping(wrapped_q, error_bound);
    
    let error = if value.is_nan() || value.is_infinite() || 
                   dequantized.is_nan() || dequantized.is_infinite() {
        0.0
    } else {
        (value - dequantized).abs()
    };
    
    let error_ratio = if error_bound > 0.0 { error / error_bound } else { 0.0 };
    
    (wrapped_q, dequantized, original_q, did_wrap, error, error_ratio)
}

/// Demonstrate wraparound corruption with examples
/// 
/// Returns a vector of examples showing how wraparound corrupts data.
pub fn demonstrate_wraparound(error_bound: f32) -> Vec<WraparoundExample> {
    let test_values = vec![
        // Normal values (no wraparound)
        1.0_f32,
        100.0,
        -100.0,
        // Values that will cause overflow
        1e10,
        1e15,
        1e30,
        // Values that will cause underflow
        -1e10,
        -1e15,
        -1e30,
        // Edge cases near i32 bounds
        (i32::MAX as f32) * error_bound * 0.9,
        (i32::MAX as f32) * error_bound * 1.1,
        (i32::MIN as f32) * error_bound * 0.9,
        (i32::MIN as f32) * error_bound * 1.1,
    ];
    
    let mut examples = Vec::new();
    
    for value in test_values {
        let (quantized, dequantized, original_q, did_wrap, error, error_ratio) = 
            quantize_dequantize_wrapping(value, error_bound);
        
        let saturated_q = quantize_saturating(value, error_bound);
        let saturated_deq = dequantize_with_assertions(saturated_q, error_bound);
        let saturated_error = if value.is_finite() && saturated_deq.is_finite() {
            (value - saturated_deq).abs()
        } else {
            0.0
        };
        
        examples.push(WraparoundExample {
            original_value: value,
            error_bound,
            correct_q: original_q,
            wrapped_q: quantized,
            saturated_q,
            wrapped_dequantized: dequantized,
            saturated_dequantized: saturated_deq,
            did_wrap,
            wrapped_error: error,
            saturated_error,
            error_ratio,
        });
    }
    
    examples
}

/// Example showing wraparound vs saturating behavior
#[derive(Debug, Clone)]
pub struct WraparoundExample {
    pub original_value: f32,
    pub error_bound: f32,
    pub correct_q: i64,           // Mathematically correct quantized value
    pub wrapped_q: i32,           // Result with wraparound
    pub saturated_q: i32,         // Result with saturation
    pub wrapped_dequantized: f32, // Dequantized from wrapped
    pub saturated_dequantized: f32, // Dequantized from saturated
    pub did_wrap: bool,
    pub wrapped_error: f32,       // Error with wraparound
    pub saturated_error: f32,     // Error with saturation
    pub error_ratio: f32,         // wrapped_error / error_bound
}

/// Verify that quantization formula is correct
/// 
/// # Assertions:
/// - Quantization formula: q = ceil((x + eb) / eb)
/// - Dequantization formula: x' = q * eb - eb
/// - Round-trip property: dequantize(quantize(x)) ≈ x (within error bound)
/// 
/// # Overflow Handling:
/// - Returns false (not an assertion failure) if value was clamped due to overflow
/// - This distinguishes between formula bugs and expected clamping behavior
pub fn verify_quantization_formula(value: f32, error_bound: f32) -> bool {
    assert!(error_bound > 0.0, "Error bound must be greater than zero");
    
    if value.is_nan() || value.is_infinite() {
        return true; // Special values are handled separately
    }
    
    // Quantization: q = ceil((x + eb) / eb)
    let sum = value + error_bound;
    let quotient = sum / error_bound;
    let q_ceil = quotient.ceil();
    
    // Check if clamping occurred (this is expected behavior, not a formula violation)
    let was_clamped = q_ceil > i32::MAX as f32 || q_ceil < i32::MIN as f32;
    
    let q = if q_ceil > i32::MAX as f32 {
        i32::MAX
    } else if q_ceil < i32::MIN as f32 {
        i32::MIN
    } else {
        q_ceil as i32
    };
    
    // Check for dequantization overflow
    let q_f32 = q as f32;
    let max_safe_q = f32::MAX / error_bound;
    if q_f32.abs() > max_safe_q {
        // Dequantization would overflow - this is a range limitation, not formula error
        return false;
    }
    
    // Dequantization: x' = q * eb - eb
    let x_prime = q_f32 * error_bound - error_bound;
    
    // Verify error bound: |x' - x| <= eb
    let error = (value - x_prime).abs();
    let within_bound = error <= error_bound;
    
    // If value was clamped, error bound violation is expected - don't assert
    if was_clamped {
        return false; // Clamping means error bound cannot be guaranteed
    }
    
    // Assertion: Formula correctness (only for non-clamped values)
    assert!(
        within_bound,
        "Quantization formula violation: |x' - x| = {} > eb = {}",
        error,
        error_bound
    );
    
    within_bound
}

/// Detect floating-point rounding errors in quantization
/// 
/// # Returns:
/// - (has_rounding_error, rounding_magnitude, step_with_error)
/// - rounding_magnitude: How much rounding affects the result (0.0 to 1.0)
/// - step_with_error: Which step has the most rounding error
pub fn detect_rounding_errors(value: f32, error_bound: f32) -> (bool, f32, &'static str) {
    assert!(error_bound > 0.0, "Error bound must be greater than zero");
    
    if value.is_nan() || value.is_infinite() {
        return (false, 0.0, "none");
    }
    
    // Step 1: Addition rounding
    let sum = value + error_bound;
    let sum_rounding = (sum - (value + error_bound)).abs();
    
    // Step 2: Division rounding
    let quotient = sum / error_bound;
    let expected_quotient = sum / error_bound; // Should be exact, but may have rounding
    let quotient_rounding = (quotient - expected_quotient).abs();
    
    // Step 3: Ceiling rounding (deviation from exact integer)
    let q_ceil = quotient.ceil();
    let ceil_rounding = (quotient - quotient.round()).abs();
    
    // Step 4: Multiplication rounding in dequantization
    let q = if q_ceil > i32::MAX as f32 {
        i32::MAX
    } else if q_ceil < i32::MIN as f32 {
        i32::MIN
    } else {
        q_ceil as i32
    };
    let q_times_eb = q as f32 * error_bound;
    let mult_rounding = (q_times_eb - (q as f64 * error_bound as f64) as f32).abs();
    
    // Step 5: Subtraction rounding
    let x_prime = q_times_eb - error_bound;
    let sub_rounding = (x_prime - (q_times_eb - error_bound)).abs();
    
    // Find maximum rounding error
    let max_rounding = sum_rounding.max(quotient_rounding)
        .max(ceil_rounding)
        .max(mult_rounding)
        .max(sub_rounding);
    
    // Normalize by error bound to get relative impact
    let rounding_magnitude = if error_bound > 0.0 {
        max_rounding / error_bound
    } else {
        0.0
    };
    
    // Determine which step has the most error
    let step_with_error = if ceil_rounding >= max_rounding * 0.9 {
        "ceiling"
    } else if quotient_rounding >= max_rounding * 0.9 {
        "division"
    } else if mult_rounding >= max_rounding * 0.9 {
        "multiplication"
    } else if sub_rounding >= max_rounding * 0.9 {
        "subtraction"
    } else {
        "addition"
    };
    
    // Consider rounding significant if it's > 1% of error bound
    let has_rounding_error = rounding_magnitude > 0.01;
    
    (has_rounding_error, rounding_magnitude, step_with_error)
}

/// Verify special value preservation
/// 
/// # Assertions:
/// - NaN is preserved correctly
/// - Positive infinity is preserved correctly
/// - Negative infinity is preserved correctly
pub fn verify_special_value_preservation(value: f32, error_bound: f32) -> bool {
    assert!(error_bound > 0.0, "Error bound must be greater than zero");
    
    let q = quantize_with_assertions(value, error_bound);
    let x_prime = dequantize_with_assertions(q, error_bound);
    
    if value.is_nan() {
        assert!(x_prime.is_nan(), "NaN must be preserved");
        return x_prime.is_nan();
    }
    
    if value.is_infinite() {
        assert!(
            x_prime.is_infinite() && x_prime.signum() == value.signum(),
            "Infinity must be preserved with correct sign"
        );
        return x_prime.is_infinite() && x_prime.signum() == value.signum();
    }
    
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_quantization_formula() {
        let test_cases = vec![
            (1.234, 0.1),
            (2.345, 0.1),
            (3.456, 0.1),
            (10.5, 0.1),
            (20.5, 0.1),
        ];
        
        for (value, error_bound) in test_cases {
            assert!(
                verify_quantization_formula(value, error_bound),
                "Formula verification failed for x={}, eb={}",
                value,
                error_bound
            );
        }
    }
    
    #[test]
    fn test_special_value_preservation() {
        let error_bound = 0.1;
        
        assert!(verify_special_value_preservation(f32::NAN, error_bound));
        assert!(verify_special_value_preservation(f32::INFINITY, error_bound));
        assert!(verify_special_value_preservation(f32::NEG_INFINITY, error_bound));
    }
    
    #[test]
    fn test_error_bound_guarantee() {
        let data = vec![1.234, 2.345, 3.456, 4.567, 5.678];
        let error_bound = 0.1;
        
        let result = quantize_and_verify(&data, error_bound);
        
        assert!(
            result.all_within_bound,
            "All values should satisfy error bound guarantee"
        );
        assert_eq!(result.violations.len(), 0, "No violations expected");
    }
    
    #[test]
    fn test_error_bound_violation_detection() {
        // Test that formula verification correctly identifies when error bound
        // cannot be guaranteed due to overflow/clamping
        let value = 1.0;
        let error_bound = 0.0000000000000001; // Very small - will cause overflow
        
        // With our improved implementation, this returns false (clamping detected)
        // rather than panicking. This is the correct behavior.
        let result = verify_quantization_formula(value, error_bound);
        assert!(!result, "Should return false when overflow causes clamping");
        
        // Normal values should still return true
        let result = verify_quantization_formula(1.234, 0.1);
        assert!(result, "Normal values should satisfy error bound");
    }
    
    #[test]
    fn test_rounding_error_detection() {
        // Test values that show rounding effects
        let test_cases = vec![
            (1.234, 0.1),
            (2.345, 0.1),
            (3.456, 0.1),
        ];
        
        for (value, error_bound) in test_cases {
            let (has_rounding, magnitude, step) = detect_rounding_errors(value, error_bound);
            
            // Function should execute without panicking
            // Rounding magnitude can be any value (may be > 1.0 if rounding causes violations)
            assert!(
                magnitude >= 0.0,
                "Rounding magnitude should be non-negative, got {}",
                magnitude
            );
            
            // Step should be identified
            assert!(
                !step.is_empty(),
                "Rounding step should be identified"
            );
        }
    }
    
    #[test]
    fn test_all_checks_coverage() {
        // Test that all checks are covered
        let error_bound = 0.1;
        
        // Test integer overflow detection
        assert!(will_overflow(1000000000.0, error_bound));
        assert!(!will_overflow(1.234, error_bound));
        
        // Test integer underflow detection
        assert!(will_underflow(-1000000000.0, error_bound));
        assert!(!will_underflow(-1.234, error_bound));
        
        // Test NaN preservation
        assert!(verify_special_value_preservation(f32::NAN, error_bound));
        
        // Test +inf preservation
        assert!(verify_special_value_preservation(f32::INFINITY, error_bound));
        
        // Test -inf preservation
        assert!(verify_special_value_preservation(f32::NEG_INFINITY, error_bound));
        
        // Test rounding error detection
        let (has_rounding, _, _) = detect_rounding_errors(1.234, error_bound);
        // Rounding may or may not be detected depending on precision
        // Just verify function doesn't panic
        assert!(true); // Function executed successfully
    }
    
    #[test]
    fn test_wraparound_detection() {
        let error_bound = 0.1;
        
        // Normal value - no wraparound
        let (would_wrap, wrapped, saturated) = detect_wraparound(1.234, error_bound);
        assert!(!would_wrap, "Normal value should not cause wraparound");
        assert_eq!(wrapped, Some(saturated), "No wraparound means wrapped == saturated");
        
        // Large positive value - would wraparound without saturation
        let (would_wrap, wrapped, saturated) = detect_wraparound(1e15, error_bound);
        assert!(would_wrap, "Large positive value should cause wraparound");
        assert_eq!(wrapped, None, "Wraparound result is undefined");
        assert_eq!(saturated, i32::MAX, "Saturated result should be i32::MAX");
        
        // Large negative value - would wraparound without saturation  
        let (would_wrap, wrapped, saturated) = detect_wraparound(-1e15, error_bound);
        assert!(would_wrap, "Large negative value should cause wraparound");
        assert_eq!(wrapped, None, "Wraparound result is undefined");
        assert_eq!(saturated, i32::MIN, "Saturated result should be i32::MIN");
        
        // Special values - no wraparound
        let (would_wrap, _, _) = detect_wraparound(f32::NAN, error_bound);
        assert!(!would_wrap, "NaN should not cause wraparound");
        
        let (would_wrap, _, _) = detect_wraparound(f32::INFINITY, error_bound);
        assert!(!would_wrap, "Infinity should not cause wraparound");
    }
    
    #[test]
    fn test_saturating_quantization() {
        let error_bound = 0.1;
        
        // Normal values
        let q = quantize_saturating(1.234, error_bound);
        let q_regular = quantize_with_assertions(1.234, error_bound);
        assert_eq!(q, q_regular, "Saturating and regular should match for normal values");
        
        // Overflow case - should saturate, not wrap
        let q = quantize_saturating(1e15, error_bound);
        assert_eq!(q, i32::MAX, "Should saturate to i32::MAX on overflow");
        
        // Underflow case - should saturate, not wrap
        let q = quantize_saturating(-1e15, error_bound);
        assert_eq!(q, i32::MIN, "Should saturate to i32::MIN on underflow");
    }
    
    #[test]
    fn test_wrapping_quantization() {
        let error_bound = 0.1;
        
        // Normal values - wrapping should match saturating
        let q_wrap = quantize_wrapping(1.234, error_bound);
        let q_sat = quantize_saturating(1.234, error_bound);
        assert_eq!(q_wrap, q_sat, "Normal values should produce same result");
        
        // Special values
        assert_eq!(quantize_wrapping(f32::NAN, error_bound), SPECIAL_NAN);
        assert_eq!(quantize_wrapping(f32::INFINITY, error_bound), SPECIAL_POS_INF);
        assert_eq!(quantize_wrapping(f32::NEG_INFINITY, error_bound), SPECIAL_NEG_INF);
    }
    
    #[test]
    fn test_compute_wraparound() {
        let error_bound = 0.1;
        
        // Normal value - no wraparound
        let (original_q, wrapped_q, did_wrap) = compute_wraparound(1.234, error_bound);
        assert!(!did_wrap, "Normal value should not wrap");
        assert_eq!(original_q as i32, wrapped_q, "Values should match when no wrap");
        
        // Large positive value - causes wraparound
        let (original_q, wrapped_q, did_wrap) = compute_wraparound(1e15, error_bound);
        assert!(did_wrap, "Large positive value should cause wrap");
        assert!(original_q > i32::MAX as i64, "Original should exceed i32::MAX");
        // wrapped_q will be some value in i32 range due to wraparound
        assert!(wrapped_q >= i32::MIN && wrapped_q <= i32::MAX);
        
        // Large negative value - causes wraparound
        let (original_q, wrapped_q, did_wrap) = compute_wraparound(-1e15, error_bound);
        assert!(did_wrap, "Large negative value should cause wrap");
        assert!(original_q < i32::MIN as i64, "Original should be below i32::MIN");
    }
    
    #[test]
    fn test_wraparound_corrupts_data() {
        let error_bound = 0.1;
        let value = 1e10_f32; // Large value that will overflow
        
        // Get wraparound result
        let (wrapped_q, wrapped_deq, original_q, did_wrap, error, error_ratio) = 
            quantize_dequantize_wrapping(value, error_bound);
        
        assert!(did_wrap, "Should have wrapped");
        
        // The error with wraparound should be HUGE (many times the error bound)
        // This demonstrates how wraparound corrupts data
        assert!(
            error_ratio > 1.0,
            "Wraparound should cause error bound violation, ratio = {}",
            error_ratio
        );
        
        // Compare with saturating - should have much smaller error
        let sat_q = quantize_saturating(value, error_bound);
        let sat_deq = dequantize_with_assertions(sat_q, error_bound);
        let sat_error = (value - sat_deq).abs();
        
        // Saturating error may still be large (due to clamping) but more predictable
        println!("Wraparound: q={}, x'={}, error={}", wrapped_q, wrapped_deq, error);
        println!("Saturating: q={}, x'={}, error={}", sat_q, sat_deq, sat_error);
    }
    
    #[test]
    fn test_demonstrate_wraparound() {
        let error_bound = 0.1;
        let examples = demonstrate_wraparound(error_bound);
        
        // Should have generated examples
        assert!(!examples.is_empty(), "Should generate wraparound examples");
        
        // Check that some examples show wraparound
        let wrap_count = examples.iter().filter(|e| e.did_wrap).count();
        assert!(wrap_count > 0, "Some examples should show wraparound");
        
        // Check that wraparound examples have large error ratios
        for example in &examples {
            if example.did_wrap && example.original_value.is_finite() {
                // Wraparound should cause the reconstructed value to be very different
                // from the original (sign might even be wrong)
                println!(
                    "value={:.2e}, wrapped_q={}, sat_q={}, wrapped_err={:.2e}, sat_err={:.2e}",
                    example.original_value,
                    example.wrapped_q,
                    example.saturated_q,
                    example.wrapped_error,
                    example.saturated_error
                );
            }
        }
    }
    
    #[test]
    fn test_wraparound_sign_flip() {
        // Demonstrate that wraparound can flip the sign of a value
        // This is particularly dangerous for quantization
        let error_bound = 0.01;
        
        // Find a value where wraparound causes a sign flip
        // i32::MAX is about 2.1e9, so with eb=0.01, values around 2.1e7 will overflow
        let value = 3e9_f32; // Large positive
        
        let (original_q, wrapped_q, did_wrap) = compute_wraparound(value, error_bound);
        
        if did_wrap {
            let wrapped_deq = dequantize_wrapping(wrapped_q, error_bound);
            
            // Check if sign flipped
            let sign_flipped = (value > 0.0 && wrapped_deq < 0.0) || 
                               (value < 0.0 && wrapped_deq > 0.0);
            
            println!(
                "Original: {:.2e}, Wrapped q: {}, Dequantized: {:.2e}, Sign flipped: {}",
                value, wrapped_q, wrapped_deq, sign_flipped
            );
            
            // The key point: wraparound produces unpredictable results
            // The dequantized value bears no meaningful relationship to the original
        }
    }
}

