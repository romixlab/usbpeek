# usbpeek_decode

USB descriptors from bytes to named fields with their meaning, without I/O. Bad input becomes a warning in the result, never an error or a panic.

```rust
use usbpeek_decode::types::Speed;

let bytes = [7, 5, 0x81, 3, 8, 0, 4]; // an interrupt endpoint
let blocks = usbpeek_decode::descriptors(&bytes, Some(Speed::High));
assert_eq!(blocks[0].name, "Endpoint");
```
