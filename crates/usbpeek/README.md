# usbpeek

The USB tree of a Linux PC as a Rust library, read from sysfs: no root, no libusb, and nothing is sent to a device.

```rust
let snapshot = usbpeek::Reader::system().snapshot()?;
for device in snapshot.devices() {
    println!("{} {} {}", device.path, device.id, device.name);
}
```

The command `usbpeek` is in the crate `usbpeek_cli`.
