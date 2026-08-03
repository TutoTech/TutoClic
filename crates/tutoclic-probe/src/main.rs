//! Sonde de la Phase 0 de TutoClic.
//!
//! Elle répond aux deux questions qui décident de l'architecture, et à elles
//! seules. Voir SPEC.md §16 (Phase 0) et l'annexe B points 1 et 3.
//!
//! 1. **Quel type de tampon PipeWire Mutter accepte-t-il de négocier ?**
//!    `MemFd` ou `MemPtr` sont lisibles directement par le CPU. `DmaBuf` vit
//!    sur le GPU et impose un import EGL, ou GStreamer. C'est ce point qui
//!    décide si GStreamer entre dans les dépendances (SPEC.md §3.1).
//!
//! 2. **`cursor_mode = metadata` est-il accepté, et `SPA_META_Cursor` arrive-t-il
//!    sur chaque frame ?** Sans cette métadonnée, le mode automatique perd le
//!    repère de clic et le périmètre doit être renégocié (SPEC.md §4.3.3).
//!
//! Accessoirement elle vérifie le jeton de restauration, donc le critère
//! « dix captures successives sans nouvelle autorisation » de SPEC.md §15.2
//! point 4 : relancer la sonde une deuxième fois ne doit plus afficher de
//! dialogue de consentement.
//!
//! Cette sonde ne capture rien, n'écrit aucune image, et ne conserve que le
//! jeton de restauration.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use anyhow::{Context, Result};
use ashpd::desktop::screencast::{CursorMode, Screencast, SourceType};
use ashpd::desktop::PersistMode;
use ashpd::WindowIdentifier;
use pipewire as pw;
use pw::spa;

/// Nombre de frames observées avant de conclure.
const FRAMES_TO_OBSERVE: u32 = 30;

/// Garde-fou : si le flux ne démarre pas, on ne bloque pas indéfiniment.
const TIMEOUT: Duration = Duration::from_secs(20);

/// Ce que la sonde a effectivement observé.
#[derive(Debug, Default)]
struct Report {
    frames: u32,
    /// Types de tampon vus, dans l'ordre d'apparition.
    data_types: Vec<String>,
    /// Nombre de frames portant une métadonnée `SPA_META_Cursor`.
    frames_with_cursor_meta: u32,
    /// Première et dernière position de curseur observées.
    first_cursor: Option<(i32, i32)>,
    last_cursor: Option<(i32, i32)>,
    /// Nombre de métadonnées présentes sur la première frame.
    metas_on_first_frame: u32,
    negotiated_size: Option<(u32, u32)>,
}

fn state_file() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let mut home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
            home.push(".local/state");
            home
        });
    base.join("tutoclic/probe-restore-token")
}

fn read_restore_token() -> Option<String> {
    std::fs::read_to_string(state_file())
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

fn write_restore_token(token: &str) -> Result<()> {
    let path = state_file();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&path, token)?;
    Ok(())
}

#[async_std::main]
async fn main() -> Result<()> {
    println!("== Sonde Phase 0 de TutoClic ==");
    let session_type = std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "inconnue".into());
    println!("session = {session_type}");
    if session_type != "wayland" {
        println!(
            "  ATTENTION : la plateforme de référence est Wayland (SPEC.md §1.3).\n\
             \x20 Un résultat obtenu hors session Wayland ne conclut rien pour la Phase 0."
        );
    }

    // --- Étape 1 : le portail --------------------------------------------
    let previous_token = read_restore_token();
    println!(
        "\n[1/3] Portail ScreenCast — jeton de restauration : {}",
        if previous_token.is_some() {
            "présent, on tente la restauration"
        } else {
            "absent, premier passage"
        }
    );

    let proxy = Screencast::new()
        .await
        .context("le portail ScreenCast est injoignable")?;
    let session = proxy
        .create_session()
        .await
        .context("CreateSession a échoué")?;

    proxy
        .select_sources(
            &session,
            CursorMode::Metadata,
            SourceType::Monitor.into(),
            false,
            previous_token.as_deref(),
            PersistMode::ExplicitlyRevoked,
        )
        .await
        .context(
            "SelectSources a échoué. Si le portail refuse CursorMode::Metadata, \
             c'est la réponse à l'annexe B point 3, et le mode automatique perd \
             le repère de clic",
        )?;

    let response = proxy
        .start(&session, &WindowIdentifier::default())
        .await
        .context("Start a échoué")?
        .response()
        .context("l'utilisateur a refusé le partage, ou le portail a annulé")?;

    println!("      CursorMode::Metadata accepté par le portail : OUI");

    match response.restore_token() {
        Some(token) => {
            write_restore_token(token).context("enregistrement du jeton de restauration")?;
            println!("      jeton de restauration reçu et enregistré");
            println!(
                "      -> relance la sonde : elle ne doit plus rien demander (SPEC.md §15.2 pt 4)"
            );
        }
        None => println!(
            "      AUCUN jeton de restauration renvoyé. PersistMode::ExplicitlyRevoked \
             n'est pas honoré ici : chaque session redemandera le consentement."
        ),
    }

    let streams = response.streams();
    let stream_info = streams
        .first()
        .context("le portail n'a renvoyé aucun flux")?;
    let node_id = stream_info.pipe_wire_node_id();
    println!(
        "      flux : node id {}, taille {:?}, position {:?}",
        node_id,
        stream_info.size(),
        stream_info.position()
    );

    let fd = proxy
        .open_pipe_wire_remote(&session)
        .await
        .context("OpenPipeWireRemote a échoué")?;

    // --- Étape 2 : le flux PipeWire --------------------------------------
    println!("\n[2/3] Flux PipeWire — observation de {FRAMES_TO_OBSERVE} frames au plus");
    let report = observe_stream(fd, node_id)?;

    // --- Étape 3 : le verdict --------------------------------------------
    print_verdict(&report);
    Ok(())
}

/// Se connecte au flux et observe les tampons et les métadonnées.
fn observe_stream(fd: std::os::fd::OwnedFd, node_id: u32) -> Result<Report> {
    pw::init();
    let mainloop = pw::main_loop::MainLoop::new(None).context("MainLoop")?;
    let context = pw::context::Context::new(&mainloop).context("Context")?;
    let core = context
        .connect_fd(fd, None)
        .context("connexion au démon PipeWire par le descripteur du portail")?;

    let report = Rc::new(RefCell::new(Report::default()));

    let stream = pw::stream::Stream::new(
        &core,
        "tutoclic-probe",
        pw::properties::properties! {
            *pw::keys::MEDIA_TYPE => "Video",
            *pw::keys::MEDIA_CATEGORY => "Capture",
            *pw::keys::MEDIA_ROLE => "Screen",
        },
    )
    .context("création du flux")?;

    let quit_on_done = mainloop.clone();
    let report_for_process = Rc::clone(&report);
    let report_for_params = Rc::clone(&report);

    let _listener = stream
        .add_local_listener_with_user_data(())
        .param_changed(move |_stream, _data, id, param| {
            let Some(param) = param else { return };
            if id != spa::param::ParamType::Format.as_raw() {
                return;
            }
            let Ok((media_type, media_subtype)) = spa::param::format_utils::parse_format(param)
            else {
                return;
            };
            if media_type != spa::param::format::MediaType::Video
                || media_subtype != spa::param::format::MediaSubtype::Raw
            {
                return;
            }
            let mut info = spa::param::video::VideoInfoRaw::new();
            if info.parse(param).is_ok() {
                let size = info.size();
                report_for_params.borrow_mut().negotiated_size = Some((size.width, size.height));
            }
        })
        .process(move |stream, _data| {
            // SAFETY : on emprunte le tampon brut le temps de lire ses
            // métadonnées, puis on le rend immédiatement avec
            // queue_raw_buffer. Aucune donnée d'image n'est lue, copiée ni
            // conservée : seuls le type de tampon et la position du curseur
            // sont extraits.
            unsafe {
                let raw = stream.dequeue_raw_buffer();
                if raw.is_null() {
                    return;
                }
                let spa_buffer = (*raw).buffer;
                if !spa_buffer.is_null() {
                    let mut r = report_for_process.borrow_mut();
                    r.frames += 1;
                    if r.frames == 1 {
                        r.metas_on_first_frame = (*spa_buffer).n_metas;
                    }

                    // Question 1 : le type de tampon.
                    let n_datas = (*spa_buffer).n_datas as usize;
                    if n_datas > 0 && !(*spa_buffer).datas.is_null() {
                        let datas = std::slice::from_raw_parts((*spa_buffer).datas, n_datas);
                        for d in datas {
                            let label = format!("{:?}", spa::buffer::DataType::from_raw(d.type_));
                            if !r.data_types.contains(&label) {
                                r.data_types.push(label);
                            }
                        }
                    }

                    // Question 2 : la métadonnée de curseur.
                    let cursor = spa::sys::spa_buffer_find_meta_data(
                        spa_buffer,
                        spa::sys::SPA_META_Cursor,
                        std::mem::size_of::<spa::sys::spa_meta_cursor>(),
                    ) as *const spa::sys::spa_meta_cursor;
                    if !cursor.is_null() {
                        r.frames_with_cursor_meta += 1;
                        let p = (*cursor).position;
                        let pos = (p.x, p.y);
                        if r.first_cursor.is_none() {
                            r.first_cursor = Some(pos);
                        }
                        r.last_cursor = Some(pos);
                    }

                    if r.frames >= FRAMES_TO_OBSERVE {
                        quit_on_done.quit();
                    }
                }
                stream.queue_raw_buffer(raw);
            }
        })
        .register()
        .context("enregistrement des rappels du flux")?;

    // Format demandé : vidéo brute, en laissant le serveur choisir la taille et
    // la cadence. Une sonde n'a pas à contraindre la négociation.
    let obj = spa::pod::object! {
        spa::utils::SpaTypes::ObjectParamFormat,
        spa::param::ParamType::EnumFormat,
        spa::pod::property!(
            spa::param::format::FormatProperties::MediaType,
            Id,
            spa::param::format::MediaType::Video
        ),
        spa::pod::property!(
            spa::param::format::FormatProperties::MediaSubtype,
            Id,
            spa::param::format::MediaSubtype::Raw
        ),
        spa::pod::property!(
            spa::param::format::FormatProperties::VideoFormat,
            Choice,
            Enum,
            Id,
            spa::param::video::VideoFormat::BGRx,
            spa::param::video::VideoFormat::BGRx,
            spa::param::video::VideoFormat::RGBx,
            spa::param::video::VideoFormat::BGRA,
            spa::param::video::VideoFormat::RGBA
        ),
    };
    let values: Vec<u8> = spa::pod::serialize::PodSerializer::serialize(
        std::io::Cursor::new(Vec::new()),
        &spa::pod::Value::Object(obj),
    )
    .context("sérialisation du format")?
    .0
    .into_inner();
    let mut params = [spa::pod::Pod::from_bytes(&values).context("pod de format invalide")?];

    stream
        .connect(
            spa::utils::Direction::Input,
            Some(node_id),
            pw::stream::StreamFlags::AUTOCONNECT | pw::stream::StreamFlags::MAP_BUFFERS,
            &mut params,
        )
        .context("connexion au node du portail")?;

    // Garde-fou de temps : si aucune frame n'arrive, on sort quand même.
    let quit_on_timeout = mainloop.clone();
    let timer = mainloop.loop_().add_timer(move |_| quit_on_timeout.quit());
    let _ = timer.update_timer(Some(TIMEOUT), None);

    mainloop.run();

    let observed = report.borrow();
    Ok(Report {
        frames: observed.frames,
        data_types: observed.data_types.clone(),
        frames_with_cursor_meta: observed.frames_with_cursor_meta,
        first_cursor: observed.first_cursor,
        last_cursor: observed.last_cursor,
        metas_on_first_frame: observed.metas_on_first_frame,
        negotiated_size: observed.negotiated_size,
    })
}

fn print_verdict(r: &Report) {
    println!("\n[3/3] Verdict");
    println!("      frames observées : {}", r.frames);

    if r.frames == 0 {
        println!(
            "      AUCUNE frame reçue avant expiration du délai. Le portail a accordé la\n\
             \x20     session mais le flux n'a rien livré. À investiguer avant de conclure :\n\
             \x20     pw-top, pw-dump, et les journaux de xdg-desktop-portal-gnome."
        );
        return;
    }

    if let Some((w, h)) = r.negotiated_size {
        println!("      format négocié : {w}x{h}");
    }
    println!(
        "      métadonnées sur la 1re frame : {}",
        r.metas_on_first_frame
    );

    println!("\n      QUESTION 1 — type de tampon (annexe B pt 1, SPEC.md §3.1)");
    println!("      types vus : {:?}", r.data_types);
    let cpu_readable = r
        .data_types
        .iter()
        .any(|t| t.contains("MemFd") || t.contains("MemPtr"));
    let dmabuf = r.data_types.iter().any(|t| t.contains("DmaBuf"));
    match (cpu_readable, dmabuf) {
        (true, false) => println!(
            "      -> CHEMIN PRÉFÉRÉ DISPONIBLE. Tampons lisibles par le CPU.\n\
             \x20        GStreamer reste HORS des dépendances. §3.1 tient tel quel."
        ),
        (false, true) => println!(
            "      -> DMA-BUF IMPOSÉ. Le repli de §3.1 s'applique : pipewiresrc plus\n\
             \x20        videoconvert plus appsink de GStreamer. Mettre à jour §3.1 et la\n\
             \x20        liste de dépendances de §13.1 avant la Phase 1a."
        ),
        (true, true) => println!(
            "      -> LES DEUX SONT OFFERTS. Négocier explicitement MemFd ou MemPtr en\n\
             \x20        restreignant le paramètre Buffers, et GStreamer reste dehors."
        ),
        (false, false) => println!("      -> type inattendu, à investiguer avant de trancher."),
    }

    println!("\n      QUESTION 2 — SPA_META_Cursor (annexe B pt 3, SPEC.md §4.3.3)");
    println!(
        "      frames portant la métadonnée : {} sur {}",
        r.frames_with_cursor_meta, r.frames
    );
    match (r.first_cursor, r.last_cursor) {
        (Some(first), Some(last)) if r.frames_with_cursor_meta > 0 => {
            println!("      première position : {first:?}");
            println!("      dernière position  : {last:?}");
            if first == last {
                println!(
                    "      NOTE : position identique du début à la fin. Bouge la souris\n\
                     \x20     pendant la sonde pour vérifier que la position suit réellement."
                );
            }
            if r.frames_with_cursor_meta == r.frames {
                println!(
                    "      -> MÉTADONNÉE PRÉSENTE SUR CHAQUE FRAME. Le moteur de §4.3.3 est\n\
                     \x20        constructible tel qu'il est spécifié."
                );
            } else {
                println!(
                    "      -> MÉTADONNÉE INTERMITTENTE. §4.3.3 doit retenir la dernière\n\
                     \x20        position connue plutôt que d'en exiger une par frame."
                );
            }
        }
        _ => println!(
            "      -> AUCUNE MÉTADONNÉE DE CURSEUR. Le mode automatique perd le repère de\n\
             \x20        clic. Renégocier le périmètre avant d'aller plus loin (SPEC.md §16)."
        ),
    }

    println!("\n      Reporte ces réponses dans SPEC.md annexe B, points 1 et 3.");
}
