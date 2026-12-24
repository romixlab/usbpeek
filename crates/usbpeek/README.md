# usbpeek

The USB tree of a Linux PC as a Rust library, read from sysfs. It needs no root and no libusb, and it sends nothing to a device unless you ask it.

```rust
let snapshot = usbpeek::Reader::system().snapshot()?;
for device in snapshot.devices() {
    println!("{} {} {}", device.path, device.id, device.name);
}
```

The command `usbpeek` is in the crate `usbpeek_cli` of [the same repository](https://github.com/romixlab/usbpeek).
