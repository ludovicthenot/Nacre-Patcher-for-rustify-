# Sillage

*Sillage* is French for the wake of a boat: the trace it leaves on the water,
which fades behind it while it sails on.

An app that runs all day collects traces as well: pictures of a page that was
closed an hour ago, answers nobody asks for any more. Sillage remembers when
each of them was last used and tells you which ones to let go of. When somebody
comes back to one, load it again.

- It keeps no data itself, only your keys, so it works next to any `HashMap`,
  texture atlas or database.
- Traces fade faster once the app takes more memory than you like.
- No dependencies.

```rust
use sillage::{Pace, Sillage};
use std::time::{Duration, Instant};

let mut wake = Sillage::new(Pace {
    calm: Duration::from_secs(300),
    hurry: Duration::from_secs(60),
    above: 150 * 1024 * 1024,
});

// Whenever something is used:
wake.step(&"settings", Instant::now());

// Now and then:
for key in wake.fade(Instant::now(), sillage::process::used()) {
    // remove `key` from your cache
}
```

`sillage::process` also tells how much memory the app takes and, on Windows,
can put the memory of an app aside that nobody looks at.
