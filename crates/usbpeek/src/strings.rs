//! The strings that the kernel read from a device, put into its decoded descriptors.
//!
//! The descriptors hold only the index of a string. The kernel reads the strings of the device and of the interfaces
//! in use when the device is plugged in, so they are known without asking the device again.

use usbpeek_types::{Block, Device};

/// Puts the strings of `device` into the fields that name them.
pub(crate) fn fill(descriptors: &mut [Block], device: &Device) {
    for block in descriptors {
        if block.name == "Device" {
            set(block, "iManufacturer", device.manufacturer.as_ref());
            set(block, "iProduct", device.product.as_ref());
            set(block, "iSerialNumber", device.serial.as_ref());
        }
        for child in block.children.iter_mut().filter(|b| b.name == "Interface") {
            let is = |name: &str, number: u8| value(child, name) == Some(u64::from(number));
            let interface = device
                .interfaces
                .iter()
                .find(|i| is("bInterfaceNumber", i.number) && is("bAlternateSetting", i.alternate));
            set(child, "iInterface", interface.and_then(|i| i.name.as_ref()));
        }
    }
}

fn value(block: &Block, name: &str) -> Option<u64> {
    block.fields.iter().find(|f| f.name == name)?.value
}

/// Index 0 means that there is no string.
fn set(block: &mut Block, name: &str, text: Option<&String>) {
    let field = block.fields.iter_mut().find(|f| f.name == name && f.value != Some(0));
    if let (Some(field), Some(text)) = (field, text) {
        field.text = Some(format!("\"{text}\""));
    }
}
