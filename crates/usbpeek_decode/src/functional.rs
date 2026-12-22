//! The class-specific descriptors, in the order and with the names of the USB class specifications.

use crate::layout::{Layout, Repeat, Shape};
use crate::meaning::Meaning::{
    Address, AudioTerminal, Bcd, Bytes, CallManagement, Descriptor, DfuAttributes, FormatTag, FrameInterval, Id, In,
    LockDelay, LockUnit, Number, SerialControls, Text, Uuid, VideoTerminal,
};
use crate::quantity::Quantity::{
    BitRate, Bits, FourMilliamps, Frames, HeaderLatency, Hertz, Milliamps, Millis, Nanos, PowerGood, Size,
};

/// The interface a class-specific descriptor belongs to: the same type means something else in each class.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Family {
    #[default]
    Other,
    AudioControl,
    AudioControl2,
    AudioStreaming,
    AudioStreaming2,
    Midi,
    Communications,
    Hid,
    VideoControl,
    VideoStreaming,
    Dfu,
}

impl Family {
    pub(crate) const fn of(class: u8, subclass: u8, protocol: u8) -> Self {
        match (class, subclass, protocol) {
            (1, 1, 0) => Self::AudioControl,
            (1, 1, 0x20) => Self::AudioControl2,
            (1, 2, 0) => Self::AudioStreaming,
            (1, 2, 0x20) => Self::AudioStreaming2,
            (1, 3, _) => Self::Midi,
            (2 | 0x0a, _, _) => Self::Communications,
            (3, _, _) => Self::Hid,
            (0x0e, 1, _) => Self::VideoControl,
            (0x0e, 2, _) => Self::VideoStreaming,
            (0xfe, 1, _) => Self::Dfu,
            _ => Self::Other,
        }
    }
}

/// The types of class-specific descriptors.
const FUNCTIONAL: u8 = 0x21;
const INTERFACE: u8 = 0x24;
const ENDPOINT: u8 = 0x25;

struct Entry {
    family: Family,
    kind: u8,
    /// The third byte, for the types that have subtypes.
    subtype: Option<u8>,
    name: &'static str,
    fields: Layout,
    repeat: Repeat,
    tail: Layout,
    optional: Layout,
}

const fn entry(family: Family, kind: u8, subtype: u8, name: &'static str, fields: Layout) -> Entry {
    Entry { family, kind, subtype: Some(subtype), name, fields, repeat: Repeat::None, tail: &[], optional: &[] }
}

const fn functional(family: Family, name: &'static str, fields: Layout) -> Entry {
    Entry { family, kind: FUNCTIONAL, subtype: None, name, fields, repeat: Repeat::None, tail: &[], optional: &[] }
}

impl Entry {
    const fn repeat(self, repeat: Repeat) -> Self {
        Self { repeat, ..self }
    }

    const fn tail(self, tail: Layout) -> Self {
        Self { tail, ..self }
    }

    const fn optional(self, optional: Layout) -> Self {
        Self { optional, ..self }
    }
}

const SUBTYPE: Layout = &[("bDescriptorSubtype", 1, Number)];
const SOURCES: Repeat = Repeat::Counted(&[("baSourceID", 1, Number)]);
const INTERFACES: Repeat = Repeat::Fit(&[("baInterfaceNr", 1, Number)]);

const ENTRIES: &[Entry] = &[
    // Device Class Definition for Human Interface Devices 1.11, 6.2.1
    functional(Family::Hid, "HID", &[("bcdHID", 2, Bcd), ("bCountryCode", 1, Number), ("bNumDescriptors", 1, Number)])
        .repeat(Repeat::Fit(&[("bDescriptorType", 1, Descriptor), ("wDescriptorLength", 2, In(Size))])),
    // Device Firmware Upgrade 1.1, 4.1.3
    functional(
        Family::Dfu,
        "DFU functional",
        &[("bmAttributes", 1, DfuAttributes), ("wDetachTimeOut", 2, In(Millis)), ("wTransferSize", 2, In(Size))],
    )
    .optional(&[("bcdDFUVersion", 2, Bcd)]),
    // Class Definitions for Communications Devices 1.2, 5.2.3, and its subclass documents
    entry(Family::Communications, INTERFACE, 0, "CDC header", &[("bcdCDC", 2, Bcd)]),
    entry(
        Family::Communications,
        INTERFACE,
        1,
        "CDC call management",
        &[("bmCapabilities", 1, CallManagement), ("bDataInterface", 1, Number)],
    ),
    entry(Family::Communications, INTERFACE, 2, "CDC serial port", &[("bmCapabilities", 1, SerialControls)]),
    entry(Family::Communications, INTERFACE, 6, "CDC union", &[("bControlInterface", 1, Number)])
        .repeat(Repeat::Fit(&[("bSubordinateInterface", 1, Number)])),
    entry(Family::Communications, INTERFACE, 7, "CDC country", &[("iCountryCodeRelDate", 1, Text)])
        .repeat(Repeat::Fit(&[("wCountryCode", 2, Number)])),
    entry(
        Family::Communications,
        INTERFACE,
        0x0f,
        "CDC Ethernet",
        &[
            ("iMACAddress", 1, Text),
            ("bmEthernetStatistics", 4, Id),
            ("wMaxSegmentSize", 2, In(Size)),
            ("wNumberMCFilters", 2, Id),
            ("bNumberPowerFilters", 1, Number),
        ],
    ),
    entry(
        Family::Communications,
        INTERFACE,
        0x1a,
        "CDC NCM",
        &[("bcdNcmVersion", 2, Bcd), ("bmNetworkCapabilities", 1, Id)],
    ),
    entry(
        Family::Communications,
        INTERFACE,
        0x1b,
        "CDC MBIM",
        &[
            ("bcdMBIMVersion", 2, Bcd),
            ("wMaxControlMessage", 2, In(Size)),
            ("bNumberFilters", 1, Number),
            ("bMaxFilterSize", 1, In(Size)),
            ("wMaxSegmentSize", 2, In(Size)),
            ("bmNetworkCapabilities", 1, Id),
        ],
    ),
    entry(
        Family::Communications,
        INTERFACE,
        0x1c,
        "CDC MBIM extended",
        &[("bcdMBIMExtendedVersion", 2, Bcd), ("bMaxOutstandingCommandMessages", 1, Number), ("wMTU", 2, In(Size))],
    ),
    // Device Class Definition for Audio Devices 1.0, 4.3
    entry(
        Family::AudioControl,
        INTERFACE,
        1,
        "Audio control header",
        &[("bcdADC", 2, Bcd), ("wTotalLength", 2, In(Size)), ("bInCollection", 1, Number)],
    )
    .repeat(INTERFACES),
    entry(
        Family::AudioControl,
        INTERFACE,
        2,
        "Audio input terminal",
        &[
            ("bTerminalID", 1, Number),
            ("wTerminalType", 2, AudioTerminal),
            ("bAssocTerminal", 1, Number),
            ("bNrChannels", 1, Number),
            ("wChannelConfig", 2, Id),
            ("iChannelNames", 1, Text),
            ("iTerminal", 1, Text),
        ],
    ),
    entry(
        Family::AudioControl,
        INTERFACE,
        3,
        "Audio output terminal",
        &[
            ("bTerminalID", 1, Number),
            ("wTerminalType", 2, AudioTerminal),
            ("bAssocTerminal", 1, Number),
            ("bSourceID", 1, Number),
            ("iTerminal", 1, Text),
        ],
    ),
    entry(Family::AudioControl, INTERFACE, 4, "Audio mixer unit", &[("bUnitID", 1, Number), ("bNrInPins", 1, Number)])
        .repeat(SOURCES)
        .tail(&[("bNrChannels", 1, Number), ("wChannelConfig", 2, Id), ("iChannelNames", 1, Text)]),
    entry(
        Family::AudioControl,
        INTERFACE,
        5,
        "Audio selector unit",
        &[("bUnitID", 1, Number), ("bNrInPins", 1, Number)],
    )
    .repeat(SOURCES)
    .tail(&[("iSelector", 1, Text)]),
    entry(
        Family::AudioControl,
        INTERFACE,
        6,
        "Audio feature unit",
        &[("bUnitID", 1, Number), ("bSourceID", 1, Number), ("bControlSize", 1, Number)],
    )
    .repeat(Repeat::Sized("bmaControls"))
    .tail(&[("iFeature", 1, Text)]),
    entry(
        Family::AudioControl,
        INTERFACE,
        7,
        "Audio processing unit",
        &[("bUnitID", 1, Number), ("wProcessType", 2, Number), ("bNrInPins", 1, Number)],
    )
    .repeat(SOURCES)
    .tail(&[("bNrChannels", 1, Number), ("wChannelConfig", 2, Id), ("iChannelNames", 1, Text)]),
    entry(
        Family::AudioControl,
        INTERFACE,
        8,
        "Audio extension unit",
        &[("bUnitID", 1, Number), ("wExtensionCode", 2, Id), ("bNrInPins", 1, Number)],
    )
    .repeat(SOURCES)
    .tail(&[("bNrChannels", 1, Number), ("wChannelConfig", 2, Id), ("iChannelNames", 1, Text)]),
    entry(
        Family::AudioStreaming,
        INTERFACE,
        1,
        "Audio stream",
        &[("bTerminalLink", 1, Number), ("bDelay", 1, In(Frames)), ("wFormatTag", 2, FormatTag)],
    ),
    entry(
        Family::AudioStreaming,
        INTERFACE,
        2,
        "Audio format",
        &[
            ("bFormatType", 1, Number),
            ("bNrChannels", 1, Number),
            ("bSubframeSize", 1, In(Size)),
            ("bBitResolution", 1, In(Bits)),
            ("bSamFreqType", 1, Number),
        ],
    )
    .repeat(Repeat::Fit(&[("tSamFreq", 3, In(Hertz))])),
    entry(
        Family::AudioStreaming,
        ENDPOINT,
        1,
        "Audio endpoint",
        &[("bmAttributes", 1, Id), ("bLockDelayUnits", 1, LockUnit), ("wLockDelay", 2, LockDelay)],
    ),
    // Device Class Definition for Audio Devices 2.0, 4.7 to 4.10
    entry(
        Family::AudioControl2,
        INTERFACE,
        1,
        "Audio control header",
        &[("bcdADC", 2, Bcd), ("bCategory", 1, Number), ("wTotalLength", 2, In(Size)), ("bmControls", 1, Id)],
    ),
    entry(
        Family::AudioControl2,
        INTERFACE,
        2,
        "Audio input terminal",
        &[
            ("bTerminalID", 1, Number),
            ("wTerminalType", 2, AudioTerminal),
            ("bAssocTerminal", 1, Number),
            ("bCSourceID", 1, Number),
            ("bNrChannels", 1, Number),
            ("bmChannelConfig", 4, Id),
            ("iChannelNames", 1, Text),
            ("bmControls", 2, Id),
            ("iTerminal", 1, Text),
        ],
    ),
    entry(
        Family::AudioControl2,
        INTERFACE,
        3,
        "Audio output terminal",
        &[
            ("bTerminalID", 1, Number),
            ("wTerminalType", 2, AudioTerminal),
            ("bAssocTerminal", 1, Number),
            ("bSourceID", 1, Number),
            ("bCSourceID", 1, Number),
            ("bmControls", 2, Id),
            ("iTerminal", 1, Text),
        ],
    ),
    entry(Family::AudioControl2, INTERFACE, 4, "Audio mixer unit", &[("bUnitID", 1, Number), ("bNrInPins", 1, Number)])
        .repeat(SOURCES)
        .tail(&[("bNrChannels", 1, Number), ("bmChannelConfig", 4, Id), ("iChannelNames", 1, Text)]),
    entry(
        Family::AudioControl2,
        INTERFACE,
        5,
        "Audio selector unit",
        &[("bUnitID", 1, Number), ("bNrInPins", 1, Number)],
    )
    .repeat(SOURCES)
    .tail(&[("bmControls", 1, Id), ("iSelector", 1, Text)]),
    entry(
        Family::AudioControl2,
        INTERFACE,
        6,
        "Audio feature unit",
        &[("bUnitID", 1, Number), ("bSourceID", 1, Number)],
    )
    .repeat(Repeat::Fit(&[("bmaControls", 4, Id)]))
    .tail(&[("iFeature", 1, Text)]),
    entry(
        Family::AudioControl2,
        INTERFACE,
        7,
        "Audio effect unit",
        &[("bUnitID", 1, Number), ("wEffectType", 2, Number), ("bSourceID", 1, Number)],
    )
    .repeat(Repeat::Fit(&[("bmaControls", 4, Id)]))
    .tail(&[("iEffects", 1, Text)]),
    entry(
        Family::AudioControl2,
        INTERFACE,
        8,
        "Audio processing unit",
        &[("bUnitID", 1, Number), ("wProcessType", 2, Number), ("bNrInPins", 1, Number)],
    )
    .repeat(SOURCES)
    .tail(&[("bNrChannels", 1, Number), ("bmChannelConfig", 4, Id), ("iChannelNames", 1, Text)]),
    entry(
        Family::AudioControl2,
        INTERFACE,
        9,
        "Audio extension unit",
        &[("bUnitID", 1, Number), ("wExtensionCode", 2, Id), ("bNrInPins", 1, Number)],
    )
    .repeat(SOURCES)
    .tail(&[("bNrChannels", 1, Number), ("bmChannelConfig", 4, Id), ("iChannelNames", 1, Text)]),
    entry(
        Family::AudioControl2,
        INTERFACE,
        0x0a,
        "Audio clock source",
        &[
            ("bClockID", 1, Number),
            ("bmAttributes", 1, Id),
            ("bmControls", 1, Id),
            ("bAssocTerminal", 1, Number),
            ("iClockSource", 1, Text),
        ],
    ),
    entry(
        Family::AudioControl2,
        INTERFACE,
        0x0b,
        "Audio clock selector",
        &[("bClockID", 1, Number), ("bNrInPins", 1, Number)],
    )
    .repeat(Repeat::Counted(&[("baCSourceID", 1, Number)]))
    .tail(&[("bmControls", 1, Id), ("iClockSelector", 1, Text)]),
    entry(
        Family::AudioControl2,
        INTERFACE,
        0x0c,
        "Audio clock multiplier",
        &[("bClockID", 1, Number), ("bCSourceID", 1, Number), ("bmControls", 1, Id), ("iClockMultiplier", 1, Text)],
    ),
    entry(
        Family::AudioStreaming2,
        INTERFACE,
        1,
        "Audio stream",
        &[
            ("bTerminalLink", 1, Number),
            ("bmControls", 1, Id),
            ("bFormatType", 1, Number),
            ("bmFormats", 4, Id),
            ("bNrChannels", 1, Number),
            ("bmChannelConfig", 4, Id),
            ("iChannelNames", 1, Text),
        ],
    ),
    entry(Family::AudioStreaming2, INTERFACE, 2, "Audio format", &[("bFormatType", 1, Number)])
        .optional(&[("bSubslotSize", 1, In(Size)), ("bBitResolution", 1, In(Bits))]),
    entry(
        Family::AudioStreaming2,
        ENDPOINT,
        1,
        "Audio endpoint",
        &[
            ("bmAttributes", 1, Id),
            ("bmControls", 1, Id),
            ("bLockDelayUnits", 1, LockUnit),
            ("wLockDelay", 2, LockDelay),
        ],
    ),
    // Device Class Definition for MIDI Devices 1.0, 6.1 and 6.2
    entry(Family::Midi, INTERFACE, 1, "MIDI header", &[("bcdMSC", 2, Bcd), ("wTotalLength", 2, In(Size))]),
    entry(
        Family::Midi,
        INTERFACE,
        2,
        "MIDI in jack",
        &[("bJackType", 1, Number), ("bJackID", 1, Number), ("iJack", 1, Text)],
    ),
    entry(
        Family::Midi,
        INTERFACE,
        3,
        "MIDI out jack",
        &[("bJackType", 1, Number), ("bJackID", 1, Number), ("bNrInputPins", 1, Number)],
    )
    .repeat(Repeat::Counted(&[("baSourceID", 1, Number), ("baSourcePin", 1, Number)]))
    .tail(&[("iJack", 1, Text)]),
    entry(Family::Midi, ENDPOINT, 1, "MIDI endpoint", &[("bNumEmbMIDIJack", 1, Number)]).repeat(Repeat::Counted(&[(
        "baAssocJackID",
        1,
        Number,
    )])),
    // Device Class Definition for Video Devices 1.5, 3.7 to 3.9, and its payload documents
    entry(
        Family::VideoControl,
        INTERFACE,
        1,
        "Video control header",
        &[
            ("bcdUVC", 2, Bcd),
            ("wTotalLength", 2, In(Size)),
            ("dwClockFrequency", 4, In(Hertz)),
            ("bInCollection", 1, Number),
        ],
    )
    .repeat(INTERFACES),
    entry(
        Family::VideoControl,
        INTERFACE,
        2,
        "Video input terminal",
        &[
            ("bTerminalID", 1, Number),
            ("wTerminalType", 2, VideoTerminal),
            ("bAssocTerminal", 1, Number),
            ("iTerminal", 1, Text),
        ],
    )
    .optional(&[
        ("wObjectiveFocalLengthMin", 2, Number),
        ("wObjectiveFocalLengthMax", 2, Number),
        ("wOcularFocalLength", 2, Number),
        ("bControlSize", 1, Number),
        ("bmControls", 3, Id),
    ]),
    entry(
        Family::VideoControl,
        INTERFACE,
        3,
        "Video output terminal",
        &[
            ("bTerminalID", 1, Number),
            ("wTerminalType", 2, VideoTerminal),
            ("bAssocTerminal", 1, Number),
            ("bSourceID", 1, Number),
            ("iTerminal", 1, Text),
        ],
    ),
    entry(
        Family::VideoControl,
        INTERFACE,
        4,
        "Video selector unit",
        &[("bUnitID", 1, Number), ("bNrInPins", 1, Number)],
    )
    .repeat(SOURCES)
    .tail(&[("iSelector", 1, Text)]),
    entry(
        Family::VideoControl,
        INTERFACE,
        5,
        "Video processing unit",
        &[("bUnitID", 1, Number), ("bSourceID", 1, Number), ("wMaxMultiplier", 2, Number), ("bControlSize", 1, Number)],
    )
    .repeat(Repeat::Once("bmControls"))
    .tail(&[("iProcessing", 1, Text)])
    .optional(&[("bmVideoStandards", 1, Id)]),
    entry(
        Family::VideoControl,
        INTERFACE,
        6,
        "Video extension unit",
        &[
            ("bUnitID", 1, Number),
            ("guidExtensionCode", 16, Uuid),
            ("bNumControls", 1, Number),
            ("bNrInPins", 1, Number),
        ],
    )
    .repeat(SOURCES)
    .tail(&[("bControlSize", 1, Number)]),
    entry(
        Family::VideoControl,
        INTERFACE,
        7,
        "Video encoding unit",
        &[
            ("bUnitID", 1, Number),
            ("bSourceID", 1, Number),
            ("iEncoding", 1, Text),
            ("bControlSize", 1, Number),
            ("bmControls", 3, Id),
            ("bmControlsRuntime", 3, Id),
        ],
    ),
    entry(Family::VideoControl, ENDPOINT, 3, "Video interrupt endpoint", &[("wMaxTransferSize", 2, In(Size))]),
    entry(
        Family::VideoStreaming,
        INTERFACE,
        1,
        "Video input header",
        &[
            ("bNumFormats", 1, Number),
            ("wTotalLength", 2, In(Size)),
            ("bEndpointAddress", 1, Address),
            ("bmInfo", 1, Id),
            ("bTerminalLink", 1, Number),
            ("bStillCaptureMethod", 1, Number),
            ("bTriggerSupport", 1, Number),
            ("bTriggerUsage", 1, Number),
            ("bControlSize", 1, Number),
        ],
    )
    .repeat(Repeat::Sized("bmaControls")),
    entry(
        Family::VideoStreaming,
        INTERFACE,
        2,
        "Video output header",
        &[
            ("bNumFormats", 1, Number),
            ("wTotalLength", 2, In(Size)),
            ("bEndpointAddress", 1, Address),
            ("bTerminalLink", 1, Number),
        ],
    )
    .optional(&[("bControlSize", 1, Number)]),
    entry(Family::VideoStreaming, INTERFACE, 3, "Video still image frames", &[("bEndpointAddress", 1, Address)]),
    entry(
        Family::VideoStreaming,
        INTERFACE,
        4,
        "Video format, uncompressed",
        &[
            ("bFormatIndex", 1, Number),
            ("bNumFrameDescriptors", 1, Number),
            ("guidFormat", 16, Uuid),
            ("bBitsPerPixel", 1, In(Bits)),
            ("bDefaultFrameIndex", 1, Number),
            ("bAspectRatioX", 1, Number),
            ("bAspectRatioY", 1, Number),
            ("bmInterlaceFlags", 1, Id),
            ("bCopyProtect", 1, Number),
        ],
    ),
    entry(Family::VideoStreaming, INTERFACE, 5, "Video frame, uncompressed", FRAME).repeat(FRAME_INTERVALS),
    entry(
        Family::VideoStreaming,
        INTERFACE,
        6,
        "Video format, MJPEG",
        &[
            ("bFormatIndex", 1, Number),
            ("bNumFrameDescriptors", 1, Number),
            ("bmFlags", 1, Id),
            ("bDefaultFrameIndex", 1, Number),
            ("bAspectRatioX", 1, Number),
            ("bAspectRatioY", 1, Number),
            ("bmInterlaceFlags", 1, Id),
            ("bCopyProtect", 1, Number),
        ],
    ),
    entry(Family::VideoStreaming, INTERFACE, 7, "Video frame, MJPEG", FRAME).repeat(FRAME_INTERVALS),
    entry(
        Family::VideoStreaming,
        INTERFACE,
        0x0d,
        "Video color matching",
        &[("bColorPrimaries", 1, Number), ("bTransferCharacteristics", 1, Number), ("bMatrixCoefficients", 1, Number)],
    ),
    entry(
        Family::VideoStreaming,
        INTERFACE,
        0x10,
        "Video format, frame-based",
        &[
            ("bFormatIndex", 1, Number),
            ("bNumFrameDescriptors", 1, Number),
            ("guidFormat", 16, Uuid),
            ("bBitsPerPixel", 1, In(Bits)),
            ("bDefaultFrameIndex", 1, Number),
            ("bAspectRatioX", 1, Number),
            ("bAspectRatioY", 1, Number),
            ("bmInterlaceFlags", 1, Id),
            ("bCopyProtect", 1, Number),
            ("bVariableSize", 1, Number),
        ],
    ),
    entry(
        Family::VideoStreaming,
        INTERFACE,
        0x11,
        "Video frame, frame-based",
        &[
            ("bFrameIndex", 1, Number),
            ("bmCapabilities", 1, Id),
            ("wWidth", 2, Number),
            ("wHeight", 2, Number),
            ("dwMinBitRate", 4, In(BitRate)),
            ("dwMaxBitRate", 4, In(BitRate)),
            ("dwDefaultFrameInterval", 4, FrameInterval),
            ("bFrameIntervalType", 1, Number),
            ("dwBytesPerLine", 4, In(Size)),
        ],
    )
    .repeat(FRAME_INTERVALS),
];

const FRAME: Layout = &[
    ("bFrameIndex", 1, Number),
    ("bmCapabilities", 1, Id),
    ("wWidth", 2, Number),
    ("wHeight", 2, Number),
    ("dwMinBitRate", 4, In(BitRate)),
    ("dwMaxBitRate", 4, In(BitRate)),
    ("dwMaxVideoFrameBufferSize", 4, In(Size)),
    ("dwDefaultFrameInterval", 4, FrameInterval),
    ("bFrameIntervalType", 1, Number),
];

const FRAME_INTERVALS: Repeat = Repeat::Fit(&[("dwFrameInterval", 4, FrameInterval)]);

/// The hub descriptors of USB 2.0 (11.23.2.1) and USB 3.2 (10.15.2.1). A hub gives them only when asked.
pub(crate) const HUB: Layout =
    &[("bNbrPorts", 1, Number), ("wHubCharacteristics", 2, Id), ("bPwrOn2PwrGood", 1, In(PowerGood))];
pub(crate) const HUB_2: Layout = &[("bHubContrCurrent", 1, In(Milliamps))];
pub(crate) const HUB_3: Layout = &[
    ("bHubContrCurrent", 1, In(FourMilliamps)),
    ("bHubHdrDecLat", 1, In(HeaderLatency)),
    ("wHubDelay", 2, In(Nanos)),
    ("DeviceRemovable", 2, Bytes),
];

/// The shape of a class-specific descriptor on an interface of `family`, when the specification has one.
pub(crate) fn shape(family: Family, bytes: &[u8]) -> Option<Shape> {
    let of = |e: &&Entry| {
        e.family == family
            && bytes.get(1) == Some(&e.kind)
            && (e.subtype.is_none() || e.subtype.as_ref() == bytes.get(2))
    };
    let entry = ENTRIES.iter().find(of)?;
    let subtype = if entry.subtype.is_some() { SUBTYPE } else { &[] };
    let shape = Shape::new(entry.name.to_owned(), [subtype, entry.fields, &[]]);
    Some(Shape { repeat: entry.repeat, tail: entry.tail, optional: entry.optional, ..shape })
}
