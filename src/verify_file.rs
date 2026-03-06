/// Command-line tool to verify any file with assertion-based checks
/// 
/// Usage:
///   cargo run --bin verify_file -- <filepath> --quantize <error_bound> [--missing <value>]

mod quantization_assertions;
use quantization_assertions::*;
use std::env;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().collect();
    
    if args.len() < 4 {
        eprintln!("Usage: {} <filepath> --quantize <error_bound> [--missing <value>]", args[0]);
        eprintln!("Example: {} data.txt --quantize 0.1 --missing -9999.0", args[0]);
        std::process::exit(1);
    }
    
    let filepath = &args[1];
    let mut error_bound = None;
    let mut missing_value = None;
    
    // Parse arguments
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--quantize" => {
                if i + 1 < args.len() {
                    error_bound = Some(args[i + 1].parse::<f32>()?);
                    i += 2;
                } else {
                    eprintln!("Error: --quantize requires a value");
                    std::process::exit(1);
                }
            }
            "--missing" => {
                if i + 1 < args.len() {
                    missing_value = Some(args[i + 1].parse::<f32>()?);
                    i += 2;
                } else {
                    eprintln!("Error: --missing requires a value");
                    std::process::exit(1);
                }
            }
            _ => {
                eprintln!("Unknown argument: {}", args[i]);
                std::process::exit(1);
            }
        }
    }
    
    let error_bound = error_bound.ok_or("Error: --quantize is required")?;
    
    println!("==========================================");
    println!("  Assertion-Based Verification");
    println!("==========================================");
    println!("File: {}", filepath);
    println!("Error bound: {}", error_bound);
    if let Some(missing) = missing_value {
        println!("Missing value: {}", missing);
    }
    println!("");
    
    // Run verification
    match verify_file(filepath, error_bound, missing_value) {
        Ok(result) => {
            println!("=== Verification Results ===");
            println!("Total values: {}", result.total_values);
            println!("Safe values (quantized): {}", result.safe_indices.len());
            println!("Violations detected (skipped): {}", result.skipped_count);
            println!("");
            
            // Group violations by type
            let mut violations_by_type: std::collections::HashMap<&ViolationType, Vec<&Violation>> = std::collections::HashMap::new();
            for violation in &result.violations {
                violations_by_type.entry(&violation.violation_type)
                    .or_insert_with(Vec::new)
                    .push(violation);
            }
            
            println!("=== Violations Detected (Values SKIPPED from Quantization) ===");
            println!("");
            
            // Integer Overflow
            if !result.overflow_indices.is_empty() {
                println!("❌ Integer Overflow: {} values", result.overflow_indices.len());
                println!("   Indices: {:?}", result.overflow_indices);
                println!("   Details:");
                for violation in violations_by_type.get(&ViolationType::IntegerOverflow).unwrap_or(&vec![]) {
                    println!("     [{}] Value: {}, {}", violation.index, violation.original_value, violation.details);
                }
                println!("");
            }
            
            // Integer Underflow
            if !result.underflow_indices.is_empty() {
                println!("❌ Integer Underflow: {} values", result.underflow_indices.len());
                println!("   Indices: {:?}", result.underflow_indices);
                println!("   Details:");
                for violation in violations_by_type.get(&ViolationType::IntegerUnderflow).unwrap_or(&vec![]) {
                    println!("     [{}] Value: {}, {}", violation.index, violation.original_value, violation.details);
                }
                println!("");
            }
            
            // Floating-Point Overflow
            if !result.fp_overflow_indices.is_empty() {
                println!("❌ Floating-Point Overflow: {} values", result.fp_overflow_indices.len());
                println!("   Indices: {:?}", result.fp_overflow_indices);
                println!("   Details:");
                for violation in violations_by_type.get(&ViolationType::FloatingPointOverflow).unwrap_or(&vec![]) {
                    println!("     [{}] Value: {}, {}", violation.index, violation.original_value, violation.details);
                }
                println!("");
            }
            
            // Error Bound Violations
            if !result.error_bound_violation_indices.is_empty() {
                println!("❌ Error Bound Violations: {} values", result.error_bound_violation_indices.len());
                println!("   Indices: {:?}", result.error_bound_violation_indices);
                println!("   Details:");
                for violation in violations_by_type.get(&ViolationType::ErrorBoundViolation).unwrap_or(&vec![]) {
                    println!("     [{}] Value: {}, {}", violation.index, violation.original_value, violation.details);
                }
                println!("");
            }
            
            // Significant Rounding Errors
            if !result.rounding_error_indices.is_empty() {
                println!("⚠️  Significant Rounding Errors: {} values", result.rounding_error_indices.len());
                println!("   Indices: {:?}", result.rounding_error_indices);
                println!("   Details:");
                for violation in violations_by_type.get(&ViolationType::SignificantRoundingError).unwrap_or(&vec![]) {
                    println!("     [{}] Value: {}, {}", violation.index, violation.original_value, violation.details);
                }
                println!("");
            }
            
            println!("=== Safe Values (Successfully Quantized) ===");
            println!("✅ {} values passed all checks and were quantized", result.safe_indices.len());
            if !result.safe_indices.is_empty() {
                println!("   Safe indices: {:?}", result.safe_indices);
            }
            println!("");
            
            println!("=== Special Values (Preserved) ===");
            if !result.special_value_indices.is_empty() {
                println!("✅ Special values detected: {} values", result.special_value_indices.len());
                println!("   Indices: {:?}", result.special_value_indices);
                println!("   (NaN, +inf, -inf are preserved correctly)");
            } else {
                println!("✅ No special values in file");
            }
            println!("");
            
            println!("=== Summary ===");
            if result.skipped_count == 0 {
                println!("✅ All values passed verification and were quantized!");
            } else {
                println!("⚠️  {} values skipped from quantization due to violations", result.skipped_count);
                println!("   Only {} values were quantized", result.safe_indices.len());
                println!("");
                println!("Violation breakdown:");
                println!("  - Integer Overflow: {}", result.overflow_indices.len());
                println!("  - Integer Underflow: {}", result.underflow_indices.len());
                println!("  - Floating-Point Overflow: {}", result.fp_overflow_indices.len());
                println!("  - Error Bound Violations: {}", result.error_bound_violation_indices.len());
                println!("  - Significant Rounding Errors: {}", result.rounding_error_indices.len());
            }
            
            Ok(())
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            Err(e)
        }
    }
}

