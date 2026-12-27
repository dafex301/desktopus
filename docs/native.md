# The window without a browser

The program was moved from web pages in a browser engine (`ui/`, `app/`) to Rust alone (`native/`). The downloads are built from
`native/app`. Look and behaviour stay the same: `docs/interface.md` describes the design. The old window stays until the new one is
tried on Linux and macOS. Icons, brand marks and 3D models are still read from `app/icons` and `ui/`.

| Crate | Job |
|---|---|
| `native/kit` | What all share: devices, pages, items, colours, how items are drawn |
| `native/hid`, `monitor`, `media` | Sources: they list devices and describe their settings as data |
| `native/scene` | 3D models from `ui/models/*.json` |
| `native/soft` | Draws 3D with the processor |
| `native/desk` | Tray icon, start at login, battery alerts, shared files, settings |
| `native/app` | The window |

A page is `kit::Page`: plain data in, plain data out. It never blocks: `cx.work(job)` runs on a thread and its result
comes back to `receive`. Nothing in a page may know about windows, so tests drive it with `kit::preview::Desk`, and
`kit::preview::panel` draws it into a PNG without opening a window.

What is hard-coded in JavaScript as closures (`set`, `run`) is `Page::event(item id, event)` here.
