# usbpeek_decode

USB descriptors from bytes to named fields with their meaning, without I/O. Bad input becomes a warning in the result, never an error or a panic.

```rust
let blocks = usbpeek_decode::descriptors(&bytes, Some(Speed::High));
```
