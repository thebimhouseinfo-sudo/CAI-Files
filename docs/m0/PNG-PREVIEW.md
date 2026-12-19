# Native PNG preview (M0)

Explicit selection of a regular PNG starts the existing background preview route, shared with PDF. Rendering is read-only and does not call another program or need an installed graphics package. Click replaces the active tab only after success; View in New Tab keeps existing tabs. Superseded/discarded loads do not apply. PNG decoding runs on a background thread, unlike PDF's process boundary. It is not a crash sandbox.

The prototype bounds input to 32 MiB, each side to 4096 pixels and total pixels to 12 million. These are temporary preview limits, not Phase 1 conformance. Failure leaves the prior tab intact. CI covers exact pixels, malformed PNG, and an image beyond the size envelope. Native Windows UI still needs manual validation. JPEG/TIFF, full viewport transforms and review annotations are not introduced by this increment.
