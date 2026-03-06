# FormalSZp

Assertion-based verification for SZp quantization with overflow/underflow detection.

## Overview

This project provides comprehensive verification for SZp quantization, including:

- **Error bound guarantees**: Verifies |x' - x| <= eb for all quantized values
- **Overflow/Underflow detection**: Detects integer overflow and underflow before they occur
- **Wraparound simulation**: Demonstrates how compiler wraparound corrupts quantization
- **Special value handling**: Proper handling of NaN, +inf, -inf
- **Rounding error detection**: Identifies floating-point precision issues

## Building

```bash
cargo build --release
```

## Running

Verify a data file:

```bash
cargo run --bin verify_file -- data_sample.txt --quantize 0.1
```

With missing value marker:

```bash
cargo run --bin verify_file -- data_all_observations.txt --quantize 0.1 --missing -9999.0
```

## Testing

Run all tests:

```bash
cargo test
```

Run specific tests:

```bash
cargo test --lib quantization_assertions
```

## Project Structure

```
FormalSZp/
├── src/
│   ├── lib.rs                      # Library exports
│   ├── main.rs                     # Main binary
│   ├── quantization_assertions.rs  # Core quantization with assertions
│   └── verify_file.rs              # File verification binary
├── data_*.txt                      # Test data files
├── Cargo.toml                      # Project configuration
└── README.md
```

## Key Functions

### Quantization
- `quantize_with_assertions()` - Quantize with saturation (safe)
- `quantize_wrapping()` - Quantize with wraparound (demonstrates corruption)
- `quantize_saturating()` - Explicit saturating quantization

### Verification
- `verify_file()` - Verify a data file with all checks
- `verify_quantization_formula()` - Verify mathematical correctness
- `detect_wraparound()` - Detect potential wraparound issues

### Overflow Detection
- `will_overflow()` - Check if value will cause integer overflow
- `will_underflow()` - Check if value will cause integer underflow
- `compute_wraparound()` - Compute exact wraparound values

## License

MIT
