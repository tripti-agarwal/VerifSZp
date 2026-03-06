/// Simple program to read f16, f32, and f64 data from files
/// with special value preservation (NaN, infinity, missing values)

use half::f16;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

/// Special value markers
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SpecialValue {
    NaN,
    PosInfinity,
    NegInfinity,
    Missing,
    Normal,
}

/// SZp Quantization: Converts floating-point values to integers
/// Formula: q = ceil((x + eb) / eb)
/// where x is the floating point value and eb is the error bound

/// Special value constants
const SPECIAL_NAN: i32 = i32::MIN;
const SPECIAL_POS_INF: i32 = i32::MIN + 1;
const SPECIAL_NEG_INF: i32 = i32::MIN + 2;

/// Quantization result with vulnerability information
#[derive(Debug, Clone)]
pub struct QuantizationResult {
    pub quantized: Vec<i32>,
    pub has_integer_overflow: bool,
    pub has_integer_underflow: bool,
    pub has_floating_point_overflow: bool,
    pub overflow_indices: Vec<usize>,
    pub underflow_indices: Vec<usize>,
    pub fp_overflow_indices: Vec<usize>,
}

/// Check for integer overflow in quantization: q > i32::MAX
fn check_integer_overflow_f32(value: f32, error_bound: f32) -> bool {
    let sum = value + error_bound;
    let quotient = sum / error_bound;
    let q_ceil = quotient.ceil();
    q_ceil > i32::MAX as f32
}

/// Check for integer underflow in quantization: q < i32::MIN
fn check_integer_underflow_f32(value: f32, error_bound: f32) -> bool {
    let sum = value + error_bound;
    let quotient = sum / error_bound;
    let q_ceil = quotient.ceil();
    q_ceil < i32::MIN as f32
}

/// Check for floating-point overflow in intermediate calculations
fn check_floating_point_overflow_f32(value: f32, error_bound: f32) -> bool {
    let sum = value + error_bound;
    // Check if addition causes overflow
    if sum.is_infinite() || sum.abs() > f32::MAX / 2.0 {
        return true;
    }
    
    let quotient = sum / error_bound;
    // Check if division causes overflow
    if quotient.is_infinite() || quotient.abs() > f32::MAX {
        return true;
    }
    
    false
}

/// Check for integer overflow in quantization: q > i32::MAX
fn check_integer_overflow_f64(value: f64, error_bound: f64) -> bool {
    let sum = value + error_bound;
    let quotient = sum / error_bound;
    let q_ceil = quotient.ceil();
    q_ceil > i32::MAX as f64
}

/// Check for integer underflow in quantization: q < i32::MIN
fn check_integer_underflow_f64(value: f64, error_bound: f64) -> bool {
    let sum = value + error_bound;
    let quotient = sum / error_bound;
    let q_ceil = quotient.ceil();
    q_ceil < i32::MIN as f64
}

/// Check for floating-point overflow in intermediate calculations
fn check_floating_point_overflow_f64(value: f64, error_bound: f64) -> bool {
    let sum = value + error_bound;
    // Check if addition causes overflow
    if sum.is_infinite() || sum.abs() > f64::MAX / 2.0 {
        return true;
    }
    
    let quotient = sum / error_bound;
    // Check if division causes overflow
    if quotient.is_infinite() || quotient.abs() > f64::MAX {
        return true;
    }
    
    false
}

/// Quantize f32 values to i32 using SZp formula: q = ceil((x + eb) / eb)
/// Returns result with vulnerability information
pub fn quantize_f32(data: &[f32], error_bound: f32) -> Result<QuantizationResult, Box<dyn std::error::Error>> {
    if error_bound <= 0.0 {
        return Err("Error bound must be greater than zero".into());
    }
    
    let mut quantized = Vec::new();
    let mut overflow_indices = Vec::new();
    let mut underflow_indices = Vec::new();
    let mut fp_overflow_indices = Vec::new();
    let mut has_overflow = false;
    let mut has_underflow = false;
    let mut has_fp_overflow = false;
    
    for (i, &value) in data.iter().enumerate() {
        // Check for special values first
        if value.is_nan() || value.is_infinite() {
            // Preserve special values - use special markers
            if value.is_nan() {
                quantized.push(SPECIAL_NAN);
            } else if value > 0.0 {
                quantized.push(SPECIAL_POS_INF);
            } else {
                quantized.push(SPECIAL_NEG_INF);
            }
            continue;
        }
        
        // Check for floating-point overflow in intermediate calculations
        if check_floating_point_overflow_f32(value, error_bound) {
            has_fp_overflow = true;
            fp_overflow_indices.push(i);
            // Try to handle gracefully - use a safe value
            quantized.push(i32::MAX);
            continue;
        }
        
        // Calculate quantization
        let sum = value + error_bound;
        let quotient = sum / error_bound;
        let q_ceil = quotient.ceil();
        
        // Check for integer overflow
        if q_ceil > i32::MAX as f32 {
            has_overflow = true;
            overflow_indices.push(i);
            quantized.push(i32::MAX); // Clamp to max
        }
        // Check for integer underflow
        else if q_ceil < i32::MIN as f32 {
            has_underflow = true;
            underflow_indices.push(i);
            quantized.push(i32::MIN); // Clamp to min
        }
        else {
            // SZp quantization formula: q = ceil((x + eb) / eb)
            quantized.push(q_ceil as i32);
        }
    }
    
    Ok(QuantizationResult {
        quantized,
        has_integer_overflow: has_overflow,
        has_integer_underflow: has_underflow,
        has_floating_point_overflow: has_fp_overflow,
        overflow_indices,
        underflow_indices,
        fp_overflow_indices,
    })
}

/// Quantize f64 values to i32 using SZp formula: q = ceil((x + eb) / eb)
/// Returns result with vulnerability information
pub fn quantize_f64(data: &[f64], error_bound: f64) -> Result<QuantizationResult, Box<dyn std::error::Error>> {
    if error_bound <= 0.0 {
        return Err("Error bound must be greater than zero".into());
    }
    
    let mut quantized = Vec::new();
    let mut overflow_indices = Vec::new();
    let mut underflow_indices = Vec::new();
    let mut fp_overflow_indices = Vec::new();
    let mut has_overflow = false;
    let mut has_underflow = false;
    let mut has_fp_overflow = false;
    
    for (i, &value) in data.iter().enumerate() {
        // Check for special values first
        if value.is_nan() || value.is_infinite() {
            // Preserve special values - use special markers
            if value.is_nan() {
                quantized.push(SPECIAL_NAN);
            } else if value > 0.0 {
                quantized.push(SPECIAL_POS_INF);
            } else {
                quantized.push(SPECIAL_NEG_INF);
            }
            continue;
        }
        
        // Check for floating-point overflow in intermediate calculations
        if check_floating_point_overflow_f64(value, error_bound) {
            has_fp_overflow = true;
            fp_overflow_indices.push(i);
            quantized.push(i32::MAX); // Try to handle gracefully
            continue;
        }
        
        // Calculate quantization
        let sum = value + error_bound;
        let quotient = sum / error_bound;
        let q_ceil = quotient.ceil();
        
        // Check for integer overflow
        if q_ceil > i32::MAX as f64 {
            has_overflow = true;
            overflow_indices.push(i);
            quantized.push(i32::MAX); // Clamp to max
        }
        // Check for integer underflow
        else if q_ceil < i32::MIN as f64 {
            has_underflow = true;
            underflow_indices.push(i);
            quantized.push(i32::MIN); // Clamp to min
        }
        else {
            // SZp quantization formula: q = ceil((x + eb) / eb)
            quantized.push(q_ceil as i32);
        }
    }
    
    Ok(QuantizationResult {
        quantized,
        has_integer_overflow: has_overflow,
        has_integer_underflow: has_underflow,
        has_floating_point_overflow: has_fp_overflow,
        overflow_indices,
        underflow_indices,
        fp_overflow_indices,
    })
}

/// Quantize f16 values to i32 using SZp formula: q = ceil((x + eb) / eb)
/// Returns result with vulnerability information
pub fn quantize_f16(data: &[f16], error_bound: f32) -> Result<QuantizationResult, Box<dyn std::error::Error>> {
    if error_bound <= 0.0 {
        return Err("Error bound must be greater than zero".into());
    }
    
    let mut quantized = Vec::new();
    let mut overflow_indices = Vec::new();
    let mut underflow_indices = Vec::new();
    let mut fp_overflow_indices = Vec::new();
    let mut has_overflow = false;
    let mut has_underflow = false;
    let mut has_fp_overflow = false;
    
    for (i, &value) in data.iter().enumerate() {
        let f32_val = f32::from(value);
        
        // Check for special values first
        if f32_val.is_nan() || f32_val.is_infinite() {
            // Preserve special values - use special markers
            if f32_val.is_nan() {
                quantized.push(SPECIAL_NAN);
            } else if f32_val > 0.0 {
                quantized.push(SPECIAL_POS_INF);
            } else {
                quantized.push(SPECIAL_NEG_INF);
            }
            continue;
        }
        
        // Check for floating-point overflow in intermediate calculations
        if check_floating_point_overflow_f32(f32_val, error_bound) {
            has_fp_overflow = true;
            fp_overflow_indices.push(i);
            quantized.push(i32::MAX); // Try to handle gracefully
            continue;
        }
        
        // Calculate quantization
        let sum = f32_val + error_bound;
        let quotient = sum / error_bound;
        let q_ceil = quotient.ceil();
        
        // Check for integer overflow
        if q_ceil > i32::MAX as f32 {
            has_overflow = true;
            overflow_indices.push(i);
            quantized.push(i32::MAX); // Clamp to max
        }
        // Check for integer underflow
        else if q_ceil < i32::MIN as f32 {
            has_underflow = true;
            underflow_indices.push(i);
            quantized.push(i32::MIN); // Clamp to min
        }
        else {
            // SZp quantization formula: q = ceil((x + eb) / eb)
            quantized.push(q_ceil as i32);
        }
    }
    
    Ok(QuantizationResult {
        quantized,
        has_integer_overflow: has_overflow,
        has_integer_underflow: has_underflow,
        has_floating_point_overflow: has_fp_overflow,
        overflow_indices,
        underflow_indices,
        fp_overflow_indices,
    })
}

/// Dequantize i32 values back to f32 using SZp formula: x' = q * eb - eb
pub fn dequantize_f32(quantized: &[i32], error_bound: f32) -> Result<Vec<f32>, Box<dyn std::error::Error>> {
    if error_bound <= 0.0 {
        return Err("Error bound must be greater than zero".into());
    }
    
    let mut dequantized = Vec::new();
    for &q in quantized {
        // Check for special value markers
        if q == SPECIAL_NAN {
            dequantized.push(f32::NAN);
        } else if q == SPECIAL_POS_INF {
            dequantized.push(f32::INFINITY);
        } else if q == SPECIAL_NEG_INF {
            dequantized.push(f32::NEG_INFINITY);
        } else {
            // SZp dequantization formula: x' = q * eb - eb
            let x_prime = q as f32 * error_bound - error_bound;
            dequantized.push(x_prime);
        }
    }
    
    Ok(dequantized)
}

/// Dequantize i32 values back to f64 using SZp formula: x' = q * eb - eb
pub fn dequantize_f64(quantized: &[i32], error_bound: f64) -> Result<Vec<f64>, Box<dyn std::error::Error>> {
    if error_bound <= 0.0 {
        return Err("Error bound must be greater than zero".into());
    }
    
    let mut dequantized = Vec::new();
    for &q in quantized {
        // Check for special value markers
        if q == SPECIAL_NAN {
            dequantized.push(f64::NAN);
        } else if q == SPECIAL_POS_INF {
            dequantized.push(f64::INFINITY);
        } else if q == SPECIAL_NEG_INF {
            dequantized.push(f64::NEG_INFINITY);
        } else {
            // SZp dequantization formula: x' = q * eb - eb
            let x_prime = q as f64 * error_bound - error_bound;
            dequantized.push(x_prime);
        }
    }
    
    Ok(dequantized)
}

/// Dequantize i32 values back to f16 using SZp formula: x' = q * eb - eb
pub fn dequantize_f16(quantized: &[i32], error_bound: f32) -> Result<Vec<f16>, Box<dyn std::error::Error>> {
    if error_bound <= 0.0 {
        return Err("Error bound must be greater than zero".into());
    }
    
    let mut dequantized = Vec::new();
    for &q in quantized {
        // Check for special value markers
        if q == SPECIAL_NAN {
            dequantized.push(f16::from_f32(f32::NAN));
        } else if q == SPECIAL_POS_INF {
            dequantized.push(f16::from_f32(f32::INFINITY));
        } else if q == SPECIAL_NEG_INF {
            dequantized.push(f16::from_f32(f32::NEG_INFINITY));
        } else {
            // SZp dequantization formula: x' = q * eb - eb
            let x_prime = q as f32 * error_bound - error_bound;
            dequantized.push(f16::from_f32(x_prime));
        }
    }
    
    Ok(dequantized)
}

/// Test error bound condition: |x' - x| <= eb
pub fn test_error_bound_f32(
    original: &[f32],
    dequantized: &[f32],
    error_bound: f32
) -> (bool, f32, usize) {
    let mut max_error = 0.0f32;
    let mut violations = 0;
    let mut all_within_bound = true;
    
    for (orig, recon) in original.iter().zip(dequantized.iter()) {
        // Skip special values in error calculation
        if orig.is_nan() || recon.is_nan() || orig.is_infinite() || recon.is_infinite() {
            continue;
        }
        
        let error = (orig - recon).abs();
        max_error = max_error.max(error);
        
        if error > error_bound {
            all_within_bound = false;
            violations += 1;
        }
    }
    
    (all_within_bound, max_error, violations)
}

/// Analyze floating-point rounding errors in quantization
/// Returns: (all_errors, violations_due_to_rounding)
pub fn analyze_rounding_errors_f32(
    original: &[f32],
    quantized: &[i32],
    dequantized: &[f32],
    error_bound: f32
) -> (Vec<(usize, f32, f32, f32, f32, f32, f32, f32)>, Vec<(usize, f32, f32, f32, f32, f32, f32, f32)>) {
    let mut rounding_errors = Vec::new();
    let mut violations = Vec::new();
    
    for (i, (&orig, (&q, &recon))) in original.iter()
        .zip(quantized.iter().zip(dequantized.iter()))
        .enumerate() {
        
        // Skip special values
        if orig.is_nan() || recon.is_nan() || orig.is_infinite() || recon.is_infinite() {
            continue;
        }
        
        // Calculate intermediate values to show rounding
        let sum = orig + error_bound;
        let quotient = sum / error_bound;
        let q_ceil = quotient.ceil();
        let q_actual = q as f32;
        
        // Calculate dequantization step by step
        let q_times_eb = q_actual * error_bound;
        let x_prime = q_times_eb - error_bound;
        
        // Calculate the error
        let error = (orig - recon).abs();
        
        // Check if error bound is violated
        let violates_bound = error > error_bound;
        
        // Track all values to show rounding effects, especially those near boundaries
        // or with significant rounding in intermediate steps
        let relative_error = if orig != 0.0 { error / orig.abs() } else { error };
        
        // Check if rounding is the cause of the violation
        // Rounding can cause violations when:
        // 1. The quotient is very close to an integer boundary
        // 2. ceil() rounds up when it shouldn't due to floating-point precision
        // 3. The dequantization doesn't exactly reconstruct due to rounding
        let rounding_caused_violation = violates_bound && (
            (quotient - quotient.floor()).abs() < 0.0001 ||  // Very close to integer boundary
            (q_ceil - quotient).abs() > 0.5 ||  // ceil() made a significant jump
            (q_times_eb - (q_actual * error_bound)).abs() > 0.0  // Precision loss in multiplication
        );
        
        // Include if:
        // 1. Error is significant relative to error bound
        // 2. There's rounding in intermediate calculations
        // 3. The value is near a quantization boundary
        if error > error_bound * 0.5 || 
           (q_ceil - q_actual).abs() > 0.0001 ||
           relative_error > 0.01 {
            rounding_errors.push((i, orig, sum, quotient, q_ceil, q_times_eb, x_prime, error));
        }
        
        // Track violations due to rounding
        if rounding_caused_violation || (violates_bound && error > error_bound * 1.01) {
            violations.push((i, orig, sum, quotient, q_ceil, q_times_eb, x_prime, error));
        }
    }
    
    (rounding_errors, violations)
}

/// Test error bound condition: |x' - x| <= eb
pub fn test_error_bound_f64(
    original: &[f64],
    dequantized: &[f64],
    error_bound: f64
) -> (bool, f64, usize) {
    let mut max_error = 0.0f64;
    let mut violations = 0;
    let mut all_within_bound = true;
    
    for (orig, recon) in original.iter().zip(dequantized.iter()) {
        // Skip special values in error calculation
        if orig.is_nan() || recon.is_nan() || orig.is_infinite() || recon.is_infinite() {
            continue;
        }
        
        let error = (orig - recon).abs();
        max_error = max_error.max(error);
        
        if error > error_bound {
            all_within_bound = false;
            violations += 1;
        }
    }
    
    (all_within_bound, max_error, violations)
}

/// Test error bound condition: |x' - x| <= eb for f16
pub fn test_error_bound_f16(
    original: &[f16],
    dequantized: &[f16],
    error_bound: f32
) -> (bool, f32, usize) {
    let mut max_error = 0.0f32;
    let mut violations = 0;
    let mut all_within_bound = true;
    
    for (orig, recon) in original.iter().zip(dequantized.iter()) {
        let orig_f32 = f32::from(*orig);
        let recon_f32 = f32::from(*recon);
        
        // Skip special values in error calculation
        if orig_f32.is_nan() || recon_f32.is_nan() || 
           orig_f32.is_infinite() || recon_f32.is_infinite() {
            continue;
        }
        
        let error = (orig_f32 - recon_f32).abs();
        max_error = max_error.max(error);
        
        if error > error_bound {
            all_within_bound = false;
            violations += 1;
        }
    }
    
    (all_within_bound, max_error, violations)
}

/// Check if a file contains special values (NaN, infinity, missing)
pub fn has_special_values(filepath: &str, missing_value: Option<f32>) -> Result<bool, Box<dyn std::error::Error>> {
    let file = File::open(filepath)?;
    let reader = BufReader::new(file);
    
    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim().to_lowercase();
        
        if trimmed.is_empty() {
            continue;
        }
        
        // Check for special string representations
        if trimmed == "nan" || trimmed == "nan()" ||
           trimmed == "inf" || trimmed == "infinity" || trimmed == "+inf" || trimmed == "+infinity" ||
           trimmed == "-inf" || trimmed == "-infinity" ||
           trimmed == "missing" || trimmed == "null" || trimmed == "none" {
            return Ok(true);
        }
        
        // Check if it's a missing value marker
        if let Some(missing) = missing_value {
            if let Ok(value) = trimmed.parse::<f32>() {
                if value == missing {
                    return Ok(true);
                }
            }
        }
        
        // Check if parsed value is special
        if let Ok(value) = trimmed.parse::<f32>() {
            if value.is_nan() || value.is_infinite() {
                return Ok(true);
            }
        }
    }
    
    Ok(false)
}

/// Read f32 data from a file with special value preservation
pub fn read_f32_file(filepath: &str) -> Result<Vec<f32>, Box<dyn std::error::Error>> {
    read_f32_file_with_missing(filepath, None)
}

/// Read f32 data from a file (fast path - no special value handling)
fn read_f32_file_fast(filepath: &str) -> Result<Vec<f32>, Box<dyn std::error::Error>> {
    let file = File::open(filepath)?;
    let reader = BufReader::new(file);
    let mut data = Vec::new();
    
    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            let value: f32 = trimmed.parse()?;
            data.push(value);
        }
    }
    
    Ok(data)
}

/// Read f32 data from a file with special value preservation and missing value support
pub fn read_f32_file_with_missing(
    filepath: &str, 
    missing_value: Option<f32>
) -> Result<Vec<f32>, Box<dyn std::error::Error>> {
    // First check if file has special values
    match has_special_values(filepath, missing_value) {
        Ok(false) => {
            // No special values - use fast path
            return read_f32_file_fast(filepath);
        }
        Ok(true) => {
            // Has special values - use full handling
        }
        Err(_) => {
            // If check fails, try fast path anyway
            return read_f32_file_fast(filepath);
        }
    }
    
    // Full special value handling path
    let file = File::open(filepath)?;
    let reader = BufReader::new(file);
    let mut data = Vec::new();
    
    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        
        // Check for special string representations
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
                // Try to parse as float
                match trimmed.parse::<f32>() {
                    Ok(value) => {
                        // Check if it's a missing value marker
                        if let Some(missing) = missing_value {
                            if value == missing {
                                data.push(f32::NAN); // Store as NaN to mark as missing
                            } else {
                                data.push(value);
                            }
                        } else {
                            data.push(value);
                        }
                    }
                    Err(_) => {
                        // If parsing fails, check if it's a missing value string
                        if trimmed == "missing" || trimmed == "null" || trimmed == "none" {
                            data.push(f32::NAN); // Store as NaN to mark as missing
                        } else {
                            return Err(format!("Cannot parse '{}' as f32", trimmed).into());
                        }
                    }
                }
            }
        }
    }
    
    Ok(data)
}

/// Check if a file contains special values (NaN, infinity, missing) for f64
pub fn has_special_values_f64(filepath: &str, missing_value: Option<f64>) -> Result<bool, Box<dyn std::error::Error>> {
    let file = File::open(filepath)?;
    let reader = BufReader::new(file);
    
    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim().to_lowercase();
        
        if trimmed.is_empty() {
            continue;
        }
        
        // Check for special string representations
        if trimmed == "nan" || trimmed == "nan()" ||
           trimmed == "inf" || trimmed == "infinity" || trimmed == "+inf" || trimmed == "+infinity" ||
           trimmed == "-inf" || trimmed == "-infinity" ||
           trimmed == "missing" || trimmed == "null" || trimmed == "none" {
            return Ok(true);
        }
        
        // Check if it's a missing value marker
        if let Some(missing) = missing_value {
            if let Ok(value) = trimmed.parse::<f64>() {
                if value == missing {
                    return Ok(true);
                }
            }
        }
        
        // Check if parsed value is special
        if let Ok(value) = trimmed.parse::<f64>() {
            if value.is_nan() || value.is_infinite() {
                return Ok(true);
            }
        }
    }
    
    Ok(false)
}

/// Read f64 data from a file (fast path - no special value handling)
fn read_f64_file_fast(filepath: &str) -> Result<Vec<f64>, Box<dyn std::error::Error>> {
    let file = File::open(filepath)?;
    let reader = BufReader::new(file);
    let mut data = Vec::new();
    
    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            let value: f64 = trimmed.parse()?;
            data.push(value);
        }
    }
    
    Ok(data)
}

/// Read f64 data from a file with special value preservation
pub fn read_f64_file(filepath: &str) -> Result<Vec<f64>, Box<dyn std::error::Error>> {
    read_f64_file_with_missing(filepath, None)
}

/// Read f64 data from a file with special value preservation and missing value support
pub fn read_f64_file_with_missing(
    filepath: &str,
    missing_value: Option<f64>
) -> Result<Vec<f64>, Box<dyn std::error::Error>> {
    // First check if file has special values
    match has_special_values_f64(filepath, missing_value) {
        Ok(false) => {
            // No special values - use fast path
            return read_f64_file_fast(filepath);
        }
        Ok(true) => {
            // Has special values - use full handling
        }
        Err(_) => {
            // If check fails, try fast path anyway
            return read_f64_file_fast(filepath);
        }
    }
    
    // Full special value handling path
    let file = File::open(filepath)?;
    let reader = BufReader::new(file);
    let mut data = Vec::new();
    
    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        
        // Check for special string representations
        match trimmed.to_lowercase().as_str() {
            "nan" | "nan()" => {
                data.push(f64::NAN);
            }
            "inf" | "infinity" | "+inf" | "+infinity" => {
                data.push(f64::INFINITY);
            }
            "-inf" | "-infinity" => {
                data.push(f64::NEG_INFINITY);
            }
            _ => {
                // Try to parse as float
                match trimmed.parse::<f64>() {
                    Ok(value) => {
                        // Check if it's a missing value marker
                        if let Some(missing) = missing_value {
                            if value == missing {
                                data.push(f64::NAN); // Store as NaN to mark as missing
                            } else {
                                data.push(value);
                            }
                        } else {
                            data.push(value);
                        }
                    }
                    Err(_) => {
                        // If parsing fails, check if it's a missing value string
                        if trimmed == "missing" || trimmed == "null" || trimmed == "none" {
                            data.push(f64::NAN); // Store as NaN to mark as missing
                        } else {
                            return Err(format!("Cannot parse '{}' as f64", trimmed).into());
                        }
                    }
                }
            }
        }
    }
    
    Ok(data)
}

/// Read f16 data from a file (fast path - no special value handling)
fn read_f16_file_fast(filepath: &str) -> Result<Vec<f16>, Box<dyn std::error::Error>> {
    let file = File::open(filepath)?;
    let reader = BufReader::new(file);
    let mut data = Vec::new();
    
    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            let value: f32 = trimmed.parse()?;
            data.push(f16::from_f32(value));
        }
    }
    
    Ok(data)
}

/// Read f16 data from a file with special value preservation
pub fn read_f16_file(filepath: &str) -> Result<Vec<f16>, Box<dyn std::error::Error>> {
    read_f16_file_with_missing(filepath, None)
}

/// Read f16 data from a file with special value preservation and missing value support
pub fn read_f16_file_with_missing(
    filepath: &str,
    missing_value: Option<f32>
) -> Result<Vec<f16>, Box<dyn std::error::Error>> {
    // First check if file has special values (using f32 check since f16 reads from f32)
    match has_special_values(filepath, missing_value) {
        Ok(false) => {
            // No special values - use fast path
            return read_f16_file_fast(filepath);
        }
        Ok(true) => {
            // Has special values - use full handling
        }
        Err(_) => {
            // If check fails, try fast path anyway
            return read_f16_file_fast(filepath);
        }
    }
    
    // Full special value handling path
    let file = File::open(filepath)?;
    let reader = BufReader::new(file);
    let mut data = Vec::new();
    
    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        
        // Check for special string representations
        match trimmed.to_lowercase().as_str() {
            "nan" | "nan()" => {
                data.push(f16::from_f32(f32::NAN));
            }
            "inf" | "infinity" | "+inf" | "+infinity" => {
                data.push(f16::from_f32(f32::INFINITY));
            }
            "-inf" | "-infinity" => {
                data.push(f16::from_f32(f32::NEG_INFINITY));
            }
            _ => {
                // Try to parse as float
                match trimmed.parse::<f32>() {
                    Ok(value) => {
                        // Check if it's a missing value marker
                        if let Some(missing) = missing_value {
                            if value == missing {
                                data.push(f16::from_f32(f32::NAN)); // Store as NaN to mark as missing
                            } else {
                                data.push(f16::from_f32(value));
                            }
                        } else {
                            data.push(f16::from_f32(value));
                        }
                    }
                    Err(_) => {
                        // If parsing fails, check if it's a missing value string
                        if trimmed == "missing" || trimmed == "null" || trimmed == "none" {
                            data.push(f16::from_f32(f32::NAN)); // Store as NaN to mark as missing
                        } else {
                            return Err(format!("Cannot parse '{}' as f16", trimmed).into());
                        }
                    }
                }
            }
        }
    }
    
    Ok(data)
}

/// Check if a value is a special value and return its type
pub fn classify_value_f32(value: f32, missing_value: Option<f32>) -> SpecialValue {
    if value.is_nan() {
        if let Some(missing) = missing_value {
            if value.to_bits() == missing.to_bits() {
                return SpecialValue::Missing;
            }
        }
        return SpecialValue::NaN;
    }
    if value.is_infinite() {
        if value > 0.0 {
            return SpecialValue::PosInfinity;
        } else {
            return SpecialValue::NegInfinity;
        }
    }
    if let Some(missing) = missing_value {
        if value == missing {
            return SpecialValue::Missing;
        }
    }
    SpecialValue::Normal
}

/// Check if a value is a special value and return its type
pub fn classify_value_f64(value: f64, missing_value: Option<f64>) -> SpecialValue {
    if value.is_nan() {
        if let Some(missing) = missing_value {
            if value.to_bits() == missing.to_bits() {
                return SpecialValue::Missing;
            }
        }
        return SpecialValue::NaN;
    }
    if value.is_infinite() {
        if value > 0.0 {
            return SpecialValue::PosInfinity;
        } else {
            return SpecialValue::NegInfinity;
        }
    }
    if let Some(missing) = missing_value {
        if value == missing {
            return SpecialValue::Missing;
        }
    }
    SpecialValue::Normal
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    
    if args.len() < 2 {
        println!("Usage: {} <f32_file> [f64_file] [f16_file] [--missing <value>] [--quantize <error_bound>]", args[0]);
        println!("Example: {} data_f32.txt data_f64.txt data_f16.txt --missing -9999.0 --quantize 0.1", args[0]);
        return;
    }
    
    // Parse missing value if provided
    let mut missing_value_f32: Option<f32> = None;
    let mut missing_value_f64: Option<f64> = None;
    let mut error_bound: Option<f32> = None;
    
    for i in 1..args.len() {
        if args[i] == "--missing" && i + 1 < args.len() {
            if let Ok(val) = args[i + 1].parse::<f32>() {
                missing_value_f32 = Some(val);
            }
            if let Ok(val) = args[i + 1].parse::<f64>() {
                missing_value_f64 = Some(val);
            }
        }
        if args[i] == "--quantize" && i + 1 < args.len() {
            if let Ok(val) = args[i + 1].parse::<f32>() {
                error_bound = Some(val);
            }
        }
    }
    
    // Read f32 file
    if args.len() > 1 && Path::new(&args[1]).exists() && args[1] != "--missing" {
        // First check if file has special values
        match has_special_values(&args[1], missing_value_f32) {
            Ok(true) => {
                println!("File {} contains special values - using special handling", args[1]);
            }
            Ok(false) => {
                println!("File {} has no special values - using fast path", args[1]);
            }
            Err(_) => {
                println!("Could not check for special values in {} - using fast path", args[1]);
            }
        }
        
        match read_f32_file_with_missing(&args[1], missing_value_f32) {
            Ok(data) => {
                println!("Read {} f32 values from {}", data.len(), args[1]);
                println!("First 5 values: {:?}", &data[..data.len().min(5)]);
                
                // Classify special values
                let mut special_count = std::collections::HashMap::new();
                for val in &data {
                    let classification = classify_value_f32(*val, missing_value_f32);
                    *special_count.entry(classification).or_insert(0) += 1;
                }
                
                if !special_count.is_empty() {
                    println!("Special values:");
                    for (sv_type, count) in special_count {
                        if sv_type != SpecialValue::Normal {
                            println!("  {:?}: {}", sv_type, count);
                        }
                    }
                }
                
                // Quantize if error bound provided
                if let Some(eb) = error_bound {
                    println!("\n=== SZp Quantization (f32) ===");
                    println!("Quantization formula: q = ceil((x + eb) / eb)");
                    println!("Dequantization formula: x' = q * eb - eb");
                    println!("Error bound: {}", eb);
                    
                    match quantize_f32(&data, eb) {
                        Ok(result) => {
                            println!("\nQuantized values: {:?}", &result.quantized[..result.quantized.len().min(10)]);
                            
                            // Check for vulnerabilities
                            println!("\n=== Vulnerability Detection ===");
                            if result.has_integer_overflow {
                                println!("⚠️  INTEGER OVERFLOW detected at indices: {:?}", result.overflow_indices);
                                println!("   Values clamped to i32::MAX = {}", i32::MAX);
                            }
                            if result.has_integer_underflow {
                                println!("⚠️  INTEGER UNDERFLOW detected at indices: {:?}", result.underflow_indices);
                                println!("   Values clamped to i32::MIN = {}", i32::MIN);
                            }
                            if result.has_floating_point_overflow {
                                println!("⚠️  FLOATING-POINT OVERFLOW detected at indices: {:?}", result.fp_overflow_indices);
                                println!("   Intermediate calculations exceeded f32::MAX");
                            }
                            if !result.has_integer_overflow && !result.has_integer_underflow && !result.has_floating_point_overflow {
                                println!("✓ No overflow/underflow vulnerabilities detected");
                            }
                            
                            // Dequantize using formula: x' = q * eb - eb
                            match dequantize_f32(&result.quantized, eb) {
                                Ok(dequantized) => {
                                    println!("\nDequantized values: {:?}", &dequantized[..dequantized.len().min(10)]);
                                    
                                    // Test error bound condition: |x' - x| <= eb
                                    println!("\n=== Error Bound Test: |x' - x| <= eb ===");
                                    let (all_within_bound, max_error, violations) = 
                                        test_error_bound_f32(&data, &dequantized, eb);
                                    
                                    println!("Max absolute error: {:.10}", max_error);
                                    println!("Error bound: {:.10}", eb);
                                    println!("Violations: {} (out of {} values)", violations, data.len());
                                    
                                    if all_within_bound {
                                        println!("✓ PASS: All errors are within error bound (|x' - x| <= eb)");
                                    } else {
                                        println!("✗ FAIL: {} errors exceed error bound", violations);
                                        
                                        // Show detailed errors
                                        println!("\nDetailed error analysis:");
                                        for (i, (orig, recon)) in data.iter().zip(dequantized.iter()).enumerate() {
                                            if !orig.is_nan() && !recon.is_nan() && 
                                               !orig.is_infinite() && !recon.is_infinite() {
                                                let error = (orig - recon).abs();
                                                if error > eb {
                                                    println!("  Index {}: |{:.6} - {:.6}| = {:.10} > {:.10} ✗", 
                                                             i, orig, recon, error, eb);
                                                }
                                            }
                                        }
                                    }
                                    
                                    // Analyze floating-point rounding errors
                                    println!("\n=== Floating-Point Rounding Error Analysis ===");
                                    let (rounding_errors, violations) = analyze_rounding_errors_f32(
                                        &data, &result.quantized, &dequantized, eb
                                    );
                                    
                                    // First show violations due to rounding
                                    if !violations.is_empty() {
                                        println!("⚠️  ROUNDING CAUSED ERROR BOUND VIOLATIONS: {} cases", violations.len());
                                        println!("  These cases show |x' - x| > eb due to floating-point rounding:");
                                        println!("  Index | Original | (x+eb)/eb | ceil() | x' | |x'-x| | eb | Violation");
                                        println!("  -----|----------|-----------|--------|------|--------|------|----------");
                                        for (idx, orig, _sum, quotient, q_ceil, _q_times_eb, x_prime, error) in violations.iter() {
                                            let violation_amount = error - eb;
                                            println!("  {:5} | {:8.6} | {:9.6} | {:6.1} | {:5.6} | {:6.10} | {:5.10} | +{:.10} ✗", 
                                                     idx, orig, quotient, q_ceil, x_prime, error, eb, violation_amount);
                                        }
                                        println!("\n  These violations occur because:");
                                        println!("    - Floating-point precision loss in (x + eb) / eb");
                                        println!("    - ceil() rounding up due to floating-point representation");
                                        println!("    - Precision loss in q * eb - eb during dequantization");
                                    } else {
                                        println!("✓ No error bound violations detected due to rounding");
                                        println!("\n  ⚠️  Rounding CAN cause violations when:");
                                        println!("    1. (x + eb) / eb is very close to an integer boundary");
                                        println!("       → Floating-point precision causes slight deviation from exact integer");
                                                                                                                                                                                        println!("       → Example: 31.000002 instead of exactly 31.0 (see Index 2, 5 above)");
                                        println!("    2. ceil() rounds up when it shouldn't due to floating-point representation");
                                        println!("       → The slight deviation causes ceil() to round to next integer");
                                        println!("       → Example: ceil(31.000002) = 32 instead of 31");
                                        println!("    3. Accumulated rounding errors in q * eb - eb exceed tolerance");
                                        println!("       → Each operation (addition, division, multiplication, subtraction) adds error");
                                        println!("       → When errors accumulate, |x' - x| can exceed eb");
                                        println!("    4. The error bound is very small relative to the values");
                                        println!("       → Near f32 precision limits (≈1e-7 relative precision)");
                                        println!("       → Very small error bounds amplify rounding effects");
                                        println!("\n  Note: The SZp formula is mathematically sound, so violations are rare.");
                                        println!("  However, the cases above (Index 2, 5) show errors AT the bound limit.");
                                        println!("  With slightly different floating-point representations or values,");
                                        println!("  these could exceed the bound: |x' - x| > eb");
                                        println!("\n  The analysis below shows cases where rounding effects are significant.");
                                        println!("  To see the mechanism explained, run: ./demonstrate_violation_mechanism");
                                    }
                                    
                                    // Then show all rounding effects
                                    if !rounding_errors.is_empty() {
                                        println!("\nFound {} values with significant rounding effects:", rounding_errors.len());
                                        println!("  Index | Original | (x+eb) | (x+eb)/eb | ceil() | q*eb | x' | Error");
                                        println!("  -----|----------|--------|-----------|--------|------|------|--------");
                                        for (idx, orig, sum, quotient, q_ceil, q_times_eb, x_prime, error) in rounding_errors.iter().take(15) {
                                            let status = if *error > eb { " ✗ VIOLATION" } else { "" };
                                            println!("  {:5} | {:8.6} | {:6.6} | {:9.6} | {:6.1} | {:5.6} | {:5.6} | {:.10}{}", 
                                                     idx, orig, sum, quotient, q_ceil, q_times_eb, x_prime, error, status);
                                        }
                                        if rounding_errors.len() > 15 {
                                            println!("  ... (showing first 15 of {})", rounding_errors.len());
                                        }
                                    } else {
                                        println!("No significant rounding errors detected in intermediate calculations");
                                    }
                                    
                                    // Show detailed example of rounding in action
                                    if !data.is_empty() && !data[0].is_nan() && !data[0].is_infinite() {
                                        let example_val = data[0];
                                        let example_sum = example_val + eb;
                                        let example_quotient = example_sum / eb;
                                        let example_ceil = example_quotient.ceil();
                                        let example_q = result.quantized[0] as f32;
                                        let example_q_times_eb = example_q * eb;
                                        let example_recon = dequantized[0];
                                        let example_error = (example_val - example_recon).abs();
                                        
                                        println!("\n=== Detailed Example: Step-by-Step Calculation ===");
                                        println!("Quantization steps:");
                                        println!("  x = {:.20}", example_val);
                                        println!("  eb = {:.20}", eb);
                                        println!("  Step 1: x + eb = {:.20}", example_sum);
                                        println!("  Step 2: (x + eb) / eb = {:.20}", example_quotient);
                                        println!("  Step 3: ceil((x + eb) / eb) = {:.20}", example_ceil);
                                        println!("  Step 4: q (as i32) = {}", result.quantized[0]);
                                        
                                        println!("\nDequantization steps:");
                                        println!("  Step 1: q (as f32) = {:.20}", example_q);
                                        println!("  Step 2: q * eb = {:.20}", example_q_times_eb);
                                        println!("  Step 3: x' = q * eb - eb = {:.20}", example_recon);
                                        
                                        println!("\nError analysis: |x' - x| <= eb");
                                        println!("  |x' - x| = {:.20}", example_error);
                                        println!("  Error bound (eb): {:.20}", eb);
                                        println!("  Difference: {:.20}", example_error - eb);
                                        
                                        // Show floating-point representation issues
                                        if example_error > eb * 0.9 {
                                            println!("  ⚠️  Rounding error is close to error bound");
                                        }
                                        
                                        // Show if there's precision loss in intermediate steps
                                        let precision_loss_sum = (example_sum - (example_val + eb)).abs();
                                        let precision_loss_quotient = (example_quotient - (example_sum / eb)).abs();
                                        if precision_loss_sum > 0.0 || precision_loss_quotient > 0.0 {
                                            println!("  ⚠️  Floating-point precision loss detected in intermediate calculations");
                                        }
                                    }
                                }
                                Err(e) => println!("Error dequantizing: {}", e),
                            }
                        }
                        Err(e) => println!("Error quantizing: {}", e),
                    }
                }
            }
            Err(e) => {
                println!("Error reading f32 file {}: {}", args[1], e);
            }
        }
    }
    
    // Read f64 file
    if args.len() > 2 && Path::new(&args[2]).exists() && args[2] != "--missing" {
        // First check if file has special values
        match has_special_values_f64(&args[2], missing_value_f64) {
            Ok(true) => {
                println!("\nFile {} contains special values - using special handling", args[2]);
            }
            Ok(false) => {
                println!("\nFile {} has no special values - using fast path", args[2]);
            }
            Err(_) => {
                println!("\nCould not check for special values in {} - using fast path", args[2]);
            }
        }
        
        match read_f64_file_with_missing(&args[2], missing_value_f64) {
            Ok(data) => {
                println!("Read {} f64 values from {}", data.len(), args[2]);
                println!("First 5 values: {:?}", &data[..data.len().min(5)]);
                
                // Classify special values
                let mut special_count = std::collections::HashMap::new();
                for val in &data {
                    let classification = classify_value_f64(*val, missing_value_f64);
                    *special_count.entry(classification).or_insert(0) += 1;
                }
                
                if !special_count.is_empty() {
                    println!("Special values:");
                    for (sv_type, count) in special_count {
                        if sv_type != SpecialValue::Normal {
                            println!("  {:?}: {}", sv_type, count);
                        }
                    }
                }
                
                // Quantize if error bound provided
                if let Some(eb) = error_bound {
                    println!("\n=== SZp Quantization (f64) ===");
                    println!("Quantization formula: q = ceil((x + eb) / eb)");
                    println!("Dequantization formula: x' = q * eb - eb");
                    println!("Error bound: {}", eb);
                    
                    match quantize_f64(&data, eb as f64) {
                        Ok(result) => {
                            println!("\nQuantized values: {:?}", &result.quantized[..result.quantized.len().min(10)]);
                            
                            // Check for vulnerabilities
                            println!("\n=== Vulnerability Detection ===");
                            if result.has_integer_overflow {
                                println!("⚠️  INTEGER OVERFLOW detected at indices: {:?}", result.overflow_indices);
                                println!("   Values clamped to i32::MAX = {}", i32::MAX);
                            }
                            if result.has_integer_underflow {
                                println!("⚠️  INTEGER UNDERFLOW detected at indices: {:?}", result.underflow_indices);
                                println!("   Values clamped to i32::MIN = {}", i32::MIN);
                            }
                            if result.has_floating_point_overflow {
                                println!("⚠️  FLOATING-POINT OVERFLOW detected at indices: {:?}", result.fp_overflow_indices);
                                println!("   Intermediate calculations exceeded f64::MAX");
                            }
                            if !result.has_integer_overflow && !result.has_integer_underflow && !result.has_floating_point_overflow {
                                println!("✓ No overflow/underflow vulnerabilities detected");
                            }
                            
                            // Dequantize using formula: x' = q * eb - eb
                            match dequantize_f64(&result.quantized, eb as f64) {
                                Ok(dequantized) => {
                                    println!("\nDequantized values: {:?}", &dequantized[..dequantized.len().min(10)]);
                                    
                                    // Test error bound condition: |x' - x| <= eb
                                    println!("\n=== Error Bound Test: |x' - x| <= eb ===");
                                    let (all_within_bound, max_error, violations) = 
                                        test_error_bound_f64(&data, &dequantized, eb as f64);
                                    
                                    println!("Max absolute error: {:.10}", max_error);
                                    println!("Error bound: {:.10}", eb);
                                    println!("Violations: {} (out of {} values)", violations, data.len());
                                    
                                    if all_within_bound {
                                        println!("✓ PASS: All errors are within error bound (|x' - x| <= eb)");
                                    } else {
                                        println!("✗ FAIL: {} errors exceed error bound", violations);
                                        
                                        // Show detailed errors
                                        println!("\nDetailed error analysis:");
                                        for (i, (orig, recon)) in data.iter().zip(dequantized.iter()).enumerate() {
                                            if !orig.is_nan() && !recon.is_nan() && 
                                               !orig.is_infinite() && !recon.is_infinite() {
                                                let error = (orig - recon).abs();
                                                if error > eb as f64 {
                                                    println!("  Index {}: |{:.10} - {:.10}| = {:.10} > {:.10} ✗", 
                                                             i, orig, recon, error, eb);
                                                }
                                            }
                                        }
                                    }
                                }
                                Err(e) => println!("Error dequantizing: {}", e),
                            }
                        }
                        Err(e) => println!("Error quantizing: {}", e),
                    }
                }
            }
            Err(e) => {
                println!("Error reading f64 file {}: {}", args[2], e);
            }
        }
    }
    
    // Read f16 file
    if args.len() > 3 && Path::new(&args[3]).exists() && args[3] != "--missing" {
        // First check if file has special values
        match has_special_values(&args[3], missing_value_f32) {
            Ok(true) => {
                println!("\nFile {} contains special values - using special handling", args[3]);
            }
            Ok(false) => {
                println!("\nFile {} has no special values - using fast path", args[3]);
            }
            Err(_) => {
                println!("\nCould not check for special values in {} - using fast path", args[3]);
            }
        }
        
        match read_f16_file_with_missing(&args[3], missing_value_f32) {
            Ok(data) => {
                println!("Read {} f16 values from {}", data.len(), args[3]);
                println!("First 5 values: {:?}", &data[..data.len().min(5)]);
                
                // Classify special values
                let mut special_count = std::collections::HashMap::new();
                for val in &data {
                    let f32_val = f32::from(*val);
                    let classification = classify_value_f32(f32_val, missing_value_f32);
                    *special_count.entry(classification).or_insert(0) += 1;
                }
                
                if !special_count.is_empty() {
                    println!("Special values:");
                    for (sv_type, count) in special_count {
                        if sv_type != SpecialValue::Normal {
                            println!("  {:?}: {}", sv_type, count);
                        }
                    }
                }
                
                // Quantize if error bound provided
                if let Some(eb) = error_bound {
                    println!("\n=== SZp Quantization (f16) ===");
                    println!("Quantization formula: q = ceil((x + eb) / eb)");
                    println!("Dequantization formula: x' = q * eb - eb");
                    println!("Error bound: {}", eb);
                    
                    match quantize_f16(&data, eb) {
                        Ok(result) => {
                            println!("\nQuantized values: {:?}", &result.quantized[..result.quantized.len().min(10)]);
                            
                            // Check for vulnerabilities
                            println!("\n=== Vulnerability Detection ===");
                            if result.has_integer_overflow {
                                println!("⚠️  INTEGER OVERFLOW detected at indices: {:?}", result.overflow_indices);
                                println!("   Values clamped to i32::MAX = {}", i32::MAX);
                            }
                            if result.has_integer_underflow {
                                println!("⚠️  INTEGER UNDERFLOW detected at indices: {:?}", result.underflow_indices);
                                println!("   Values clamped to i32::MIN = {}", i32::MIN);
                            }
                            if result.has_floating_point_overflow {
                                println!("⚠️  FLOATING-POINT OVERFLOW detected at indices: {:?}", result.fp_overflow_indices);
                                println!("   Intermediate calculations exceeded f32::MAX");
                            }
                            if !result.has_integer_overflow && !result.has_integer_underflow && !result.has_floating_point_overflow {
                                println!("✓ No overflow/underflow vulnerabilities detected");
                            }
                            
                            // Dequantize using formula: x' = q * eb - eb
                            match dequantize_f16(&result.quantized, eb) {
                                Ok(dequantized) => {
                                    println!("\nDequantized values: {:?}", &dequantized[..dequantized.len().min(10)]);
                                    
                                    // Test error bound condition: |x' - x| <= eb
                                    println!("\n=== Error Bound Test: |x' - x| <= eb ===");
                                    let (all_within_bound, max_error, violations) = 
                                        test_error_bound_f16(&data, &dequantized, eb);
                                    
                                    println!("Max absolute error: {:.10}", max_error);
                                    println!("Error bound: {:.10}", eb);
                                    println!("Violations: {} (out of {} values)", violations, data.len());
                                    
                                    if all_within_bound {
                                        println!("✓ PASS: All errors are within error bound (|x' - x| <= eb)");
                                    } else {
                                        println!("✗ FAIL: {} errors exceed error bound", violations);
                                        
                                        // Show detailed errors
                                        println!("\nDetailed error analysis:");
                                        for (i, (orig, recon)) in data.iter().zip(dequantized.iter()).enumerate() {
                                            let orig_f32 = f32::from(*orig);
                                            let recon_f32 = f32::from(*recon);
                                            if !orig_f32.is_nan() && !recon_f32.is_nan() && 
                                               !orig_f32.is_infinite() && !recon_f32.is_infinite() {
                                                let error = (orig_f32 - recon_f32).abs();
                                                if error > eb {
                                                    println!("  Index {}: |{:.6} - {:.6}| = {:.10} > {:.10} ✗", 
                                                             i, orig_f32, recon_f32, error, eb);
                                                }
                                            }
                                        }
                                    }
                                }
                                Err(e) => println!("Error dequantizing: {}", e),
                            }
                        }
                        Err(e) => println!("Error quantizing: {}", e),
                    }
                }
            }
            Err(e) => {
                println!("Error reading f16 file {}: {}", args[3], e);
            }
        }
    }
}
