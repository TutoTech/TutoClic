# Rapport amont : `SPA_META_Cursor` annoncé mais jamais livré

**Non publié.** Ce fichier est le brouillon d'un signalement à faire en amont. Le
relire, puis le poster soi-même sous son propre compte. Cible probable :
`https://gitlab.gnome.org/GNOME/mutter/-/issues`, avec une mention de
`xdg-desktop-portal-gnome` si les mainteneurs le renvoient là.

Le texte ci-dessous est en anglais, langue de travail de ces projets, et peut être
copié tel quel.

---

## Title

ScreenCast portal advertises `Metadata` cursor mode but `SPA_META_Cursor` is never
attached to buffers

## Description

`xdg-desktop-portal-gnome` advertises `Metadata` in the ScreenCast portal's
`AvailableCursorModes` property, and `SelectSources` accepts
`cursor_mode = Metadata` without error. However, `SPA_META_Cursor` is never
attached to any buffer in the resulting PipeWire stream, even when the pointer is
demonstrably inside the captured area.

A control witness in the same `SPA_PARAM_Meta` request rules out a client-side
mistake: `SPA_META_VideoCrop`, requested in the same `update_params` call, at the
same moment, by the same code path, **is** delivered. Only the cursor metadata is
missing.

## Environment

- Ubuntu, GNOME, `XDG_SESSION_TYPE=wayland`
- PipeWire 1.0.5
- GTK 4.14.5, libadwaita 1.5.0
- Client written in Rust with `ashpd` 0.9.3 and `pipewire-rs` 0.8.0
- Captured source: a monitor, 1920x1080 at logical position (0, 228), and
  separately 2560x1440 at (1920, 0). Same result on both.

## Steps to reproduce

Minimal reproducer, MIT-compatible and self-contained:
<https://github.com/TutoTech/TutoClic> — `cargo run -p tutoclic-probe`.

1. Read the portal's `AvailableCursorModes` property.
2. `CreateSession`, then `SelectSources` with `cursor_mode = Metadata`,
   `persist_mode = ExplicitlyRevoked`, source type `Monitor`.
3. `Start`, then `OpenPipeWireRemote`, and connect a PipeWire stream to the
   returned node id.
4. In the stream's `param_changed` callback, once the `Format` param is set, call
   `update_params` with two `SPA_PARAM_Meta` objects:
   - `SPA_PARAM_META_type = SPA_META_VideoCrop`,
     `SPA_PARAM_META_size = sizeof(struct spa_meta_region)`
   - `SPA_PARAM_META_type = SPA_META_Cursor`,
     `SPA_PARAM_META_size = sizeof(struct spa_meta_cursor) + sizeof(struct spa_meta_bitmap) + 256*256*4`

   Note that `SPA_META_Header` is deliberately **not** requested, so that its
   presence or absence is itself informative.
5. In the `process` callback, walk `spa_buffer->metas` and record every
   `spa_meta.type_` seen.
6. Keep the pointer moving inside the captured monitor for the whole observation
   window, 15 seconds.

## Expected

`SPA_META_Cursor` present on buffers, carrying `spa_meta_cursor.position`, since
`Metadata` is advertised and was requested.

## Actual

```
modes advertised by the portal : ["Hidden", "Embedded", "Metadata"]
source types advertised        : Monitor | Window | Virtual
stream                         : 1920x1080 at logical position (0, 228)
frames observed                : 1326
metas on the first frame       : 2 ["Busy", "VideoCrop"]
requested by the client        : ["VideoCrop", "Cursor"], NOT "Header"
frames carrying SPA_META_Cursor: 0 out of 1326
```

`SPA_META_Header` is absent, which confirms the client's meta requests are what
determine the attached set. `SPA_META_VideoCrop` is present, which confirms the
request mechanism works. `SPA_META_Busy` is present without being requested, so
the compositor does add some metadata on its own. `SPA_META_Cursor` is never
attached.

## What was ruled out before filing

| Hypothesis | How it was ruled out |
|---|---|
| Client never requested the metadata | `SPA_PARAM_Meta` sent from `param_changed` on `Format`; `update_params` returns success |
| The desktop does not implement the mode | `AvailableCursorModes` advertises `Metadata` |
| Malformed size parameter | Tried both a `Choice::Range` and a fixed `Int`; `VideoCrop` uses the same fixed-`Int` shape and is honoured |
| Request mechanism has no effect | Control witness: `Header` disappears when not requested, `VideoCrop` appears when requested |
| Pointer outside the captured area | 1326 frames observed on the monitor holding the terminal the reproducer was launched from, pointer moving on it throughout |

## Impact

Any client that needs the pointer position without compositing the cursor into the
frames has no working path. Advertising a cursor mode that is never honoured is
worse than not advertising it: `SelectSources` succeeds, the stream runs, and the
client has no way to detect the gap other than observing buffers and finding
nothing. Per the portal specification, requesting a cursor mode that is *not*
advertised closes the session, so a client is entitled to treat advertisement as a
contract.

A client-visible signal would already help, even without an implementation: either
stop advertising `Metadata`, or fail `SelectSources` when it is requested.
