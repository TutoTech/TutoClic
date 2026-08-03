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

/// Durée d'observation du flux.
///
/// Une fenêtre en temps, et non en nombre de frames. La version précédente
/// s'arrêtait au bout de 30 frames, soit environ une seconde : elle demandait à
/// l'utilisateur de bouger la souris sans lui laisser le temps de le faire, ce
/// qui rendait l'absence de métadonnée de curseur inexploitable.
const OBSERVE_WINDOW: Duration = Duration::from_secs(15);

/// Assez de frames porteuses pour conclure et sortir plus tôt.
const CURSOR_FRAMES_ENOUGH: u32 = 5;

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
    /// Noms des types de métadonnées réellement livrés, dans l'ordre.
    meta_types_seen: Vec<String>,
    /// Les paramètres `SPA_PARAM_Meta` ont-ils été acceptés par le serveur.
    meta_params_pushed: bool,
    negotiated_size: Option<(u32, u32)>,
}

/// Emplacement du jeton de restauration.
///
/// Échoue plutôt que de retomber sur un chemin relatif : sans `XDG_STATE_HOME`
/// ni `HOME`, écrire dans le répertoire courant serait silencieux et surprenant.
fn state_file() -> Result<PathBuf> {
    let base = match std::env::var_os("XDG_STATE_HOME") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => {
            let home = std::env::var_os("HOME").filter(|h| !h.is_empty()).context(
                "ni XDG_STATE_HOME ni HOME ne sont définis : impossible de situer \
                 le jeton de restauration",
            )?;
            PathBuf::from(home).join(".local/state")
        }
    };
    Ok(base.join("tutoclic/probe-restore-token"))
}

fn read_restore_token() -> Option<String> {
    std::fs::read_to_string(state_file().ok()?)
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

/// Enregistre le jeton, lisible par son seul propriétaire.
///
/// SPEC.md §4.2 exige que l'application, elle, place ce jeton dans le Secret
/// Service et jamais dans un fichier en clair. La sonde ne dépend
/// volontairement pas de `libsecret`, donc elle écrit un fichier, mais en 0600
/// et en le disant : un jeton de restauration rouvre une session de partage
/// d'écran sans redemander le consentement.
fn write_restore_token(token: &str) -> Result<()> {
    use std::io::Write;

    let path = state_file()?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&path)?;
    file.write_all(token.as_bytes())?;

    // `mode` ne s'applique qu'à la création : forcer aussi sur un fichier
    // préexistant créé par une version antérieure avec un umask permissif.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    }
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

    // LE point à interroger avant tout le reste. Le portail ANNONCE les modes de
    // curseur qu'il implémente. SelectSources, lui, n'echoue pas sur un mode non
    // supporté : il l'ignore en silence. Demander Metadata sans vérifier cette
    // propriété, c'est confondre « accepté » avec « pas rejeté ».
    let available_modes = proxy.available_cursor_modes().await.ok();
    let metadata_advertised = available_modes
        .map(|m| m.contains(CursorMode::Metadata))
        .unwrap_or(false);
    match available_modes {
        Some(modes) => {
            let mut names = Vec::new();
            if modes.contains(CursorMode::Hidden) {
                names.push("Hidden");
            }
            if modes.contains(CursorMode::Embedded) {
                names.push("Embedded");
            }
            if modes.contains(CursorMode::Metadata) {
                names.push("Metadata");
            }
            println!("      modes de curseur ANNONCÉS par le portail : {names:?}");
        }
        None => {
            println!("      le portail n'expose pas AvailableCursorModes (interface trop ancienne)")
        }
    }
    if let Ok(types) = proxy.available_source_types().await {
        println!("      types de source annoncés : {types:?}");
    }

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

    println!(
        "      CursorMode::Metadata demandé, SelectSources n'a pas renvoyé d'erreur.\n\
         \x20     Ça ne prouve rien : seule la ligne « modes annoncés » ci-dessus compte."
    );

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
    println!(
        "\n[2/3] Flux PipeWire — observation pendant {} secondes",
        OBSERVE_WINDOW.as_secs()
    );

    // Instruction explicite, avec la géométrie réelle de la zone capturée.
    // Mutter n'a de position de curseur à rapporter que si le curseur est SUR
    // cette zone. Sans cette consigne, une souris restée sur un autre écran
    // produit un « 0 sur N » qui ne dit rien de la plateforme.
    match (stream_info.position(), stream_info.size()) {
        (Some((x, y)), Some((w, h))) => {
            println!(
                "      >>> BOUGE LA SOURIS SUR LA ZONE CAPTURÉE MAINTENANT <<<\n\
                 \x20     zone : {w}x{h} à la position logique ({x}, {y}).\n\
                 \x20     Si ce n'est pas l'écran où se trouve ton pointeur, amène-le dessus.\n\
                 \x20     Pour capturer un autre écran : supprime\n\
                 \x20     ~/.local/state/tutoclic/probe-restore-token puis relance."
            );
        }
        _ => println!("      >>> BOUGE LA SOURIS SUR LA ZONE CAPTURÉE MAINTENANT <<<"),
    }

    let report = observe_stream(fd, node_id)?;

    // --- Étape 3 : le verdict --------------------------------------------
    print_verdict(&report, metadata_advertised);
    Ok(())
}

/// Taille du bloc `SPA_META_Cursor` pour un curseur de `w` par `h` pixels.
///
/// La structure est suivie, quand un nouveau bitmap est disponible, d'un
/// `spa_meta_bitmap` puis des pixels. Le serveur refuse la métadonnée si la
/// taille annoncée ne peut pas contenir ce qu'il veut y écrire, d'où la plage
/// plutôt qu'une taille fixe.
fn cursor_meta_size(w: i32, h: i32) -> i32 {
    let base = std::mem::size_of::<spa::sys::spa_meta_cursor>()
        + std::mem::size_of::<spa::sys::spa_meta_bitmap>();
    base as i32 + w * h * 4
}

/// Déclare au serveur les métadonnées que la sonde veut recevoir.
///
/// À appeler quand le format vient d'être fixé. C'est le mécanisme
/// `SPA_PARAM_Meta` de PipeWire : le serveur n'attache une métadonnée à un
/// tampon que si un client l'a explicitement demandée.
fn push_meta_params(stream: &pw::stream::StreamRef) -> Result<()> {
    // TÉMOIN DE CONTRÔLE. `VideoCrop` est demandé uniquement pour savoir si ce
    // mécanisme fait quoi que ce soit.
    //
    // Les exécutions précédentes recevaient ["Busy", "Header"] et j'en concluais
    // que la demande de métadonnées fonctionnait, puisque Header y figurait.
    // C'était une inférence gratuite : Busy n'avait jamais été demandé et
    // arrivait quand même, donc PipeWire ou Mutter attache des métadonnées de
    // son propre chef. Header pouvait très bien être dans ce lot.
    //
    // `Header` n'est donc plus demandé, et `VideoCrop` l'est. Lecture du
    // résultat :
    //   - VideoCrop présent  -> le mécanisme fonctionne, et Cursor est refusé
    //                           spécifiquement : anomalie en amont ;
    //   - VideoCrop absent et Header toujours présent
    //                        -> update_params n'a aucun effet, le bug est ici.
    let video_crop = spa::pod::Object {
        type_: spa::utils::SpaTypes::ObjectParamMeta.as_raw(),
        id: spa::param::ParamType::Meta.as_raw(),
        properties: vec![
            spa::pod::Property::new(
                spa::sys::SPA_PARAM_META_type,
                spa::pod::Value::Id(spa::utils::Id(spa::sys::SPA_META_VideoCrop)),
            ),
            spa::pod::Property::new(
                spa::sys::SPA_PARAM_META_size,
                spa::pod::Value::Int(std::mem::size_of::<spa::sys::spa_meta_region>() as i32),
            ),
        ],
    };

    let cursor = spa::pod::Object {
        type_: spa::utils::SpaTypes::ObjectParamMeta.as_raw(),
        id: spa::param::ParamType::Meta.as_raw(),
        properties: vec![
            spa::pod::Property::new(
                spa::sys::SPA_PARAM_META_type,
                spa::pod::Value::Id(spa::utils::Id(spa::sys::SPA_META_Cursor)),
            ),
            // Taille FIXE, et non une plage.
            //
            // Différentiel observé sur pc-fixe : dans la même liste de
            // paramètres, Header demandé avec une taille fixe a été honoré,
            // tandis que Cursor demandé avec une Choice::Range a été ignoré en
            // silence. Le serveur a renvoyé ["Busy", "Header"] sans Cursor et
            // sans erreur. La seule variable qui différait entre les deux
            // paramètres était Int contre Choice.
            //
            // On demande donc une taille fixe assez grande pour un curseur de
            // 256 par 256, ce qui couvre un curseur à l'échelle 200 %. Un
            // tampon plus grand que nécessaire ne gêne pas le serveur.
            spa::pod::Property::new(
                spa::sys::SPA_PARAM_META_size,
                spa::pod::Value::Int(cursor_meta_size(256, 256)),
            ),
        ],
    };

    let mut buffers = Vec::new();
    for obj in [video_crop, cursor] {
        let bytes: Vec<u8> = spa::pod::serialize::PodSerializer::serialize(
            std::io::Cursor::new(Vec::new()),
            &spa::pod::Value::Object(obj),
        )
        .context("sérialisation d'un paramètre Meta")?
        .0
        .into_inner();
        buffers.push(bytes);
    }

    let mut params: Vec<&spa::pod::Pod> = Vec::with_capacity(buffers.len());
    for bytes in &buffers {
        params.push(spa::pod::Pod::from_bytes(bytes).context("pod Meta invalide")?);
    }

    stream
        .update_params(&mut params)
        .context("update_params a refusé les paramètres Meta")?;
    Ok(())
}

/// Nom lisible d'un type de métadonnée SPA.
fn meta_type_name(t: u32) -> String {
    let name = match t {
        spa::sys::SPA_META_Header => "Header",
        spa::sys::SPA_META_VideoCrop => "VideoCrop",
        spa::sys::SPA_META_VideoDamage => "VideoDamage",
        spa::sys::SPA_META_Bitmap => "Bitmap",
        spa::sys::SPA_META_Cursor => "Cursor",
        spa::sys::SPA_META_Control => "Control",
        spa::sys::SPA_META_Busy => "Busy",
        spa::sys::SPA_META_VideoTransform => "VideoTransform",
        other => return format!("inconnu({other})"),
    };
    name.to_owned()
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
        .param_changed(move |stream, _data, id, param| {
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

            // Le format est fixé : c'est ICI qu'on déclare les métadonnées
            // voulues. PipeWire n'attache que celles que le client demande, et
            // ne signale rien s'il n'en demande aucune. Sans ce bloc,
            // SPA_META_Cursor n'arrive jamais, quoi que le portail ait accepté
            // pour cursor_mode.
            //
            // Redéclaré à CHAQUE changement de format, sans garde « une seule
            // fois ». Un format peut être renégocié en cours de session, par
            // exemple quand la résolution du moniteur change (SPEC.md §4.5), et
            // les métadonnées doivent alors être redemandées.
            match push_meta_params(stream) {
                Ok(()) => report_for_params.borrow_mut().meta_params_pushed = true,
                Err(e) => eprintln!("      échec de la demande de métadonnées : {e:#}"),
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

                    // Quelles métadonnées le serveur a-t-il réellement
                    // attachées. Sans cette liste, un « 0 sur 30 » ne dit pas
                    // si la métadonnée n'a pas été demandée ou pas honorée.
                    let n_metas = (*spa_buffer).n_metas as usize;
                    if n_metas > 0 && !(*spa_buffer).metas.is_null() {
                        let metas = std::slice::from_raw_parts((*spa_buffer).metas, n_metas);
                        for m in metas {
                            let label = meta_type_name(m.type_);
                            if !r.meta_types_seen.contains(&label) {
                                r.meta_types_seen.push(label);
                            }
                        }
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

                    // Sortie anticipée seulement quand la question est répondue
                    // par l'affirmative. Sinon on laisse la fenêtre s'écouler,
                    // pour donner le temps d'amener le curseur sur la zone
                    // capturée.
                    if r.frames_with_cursor_meta >= CURSOR_FRAMES_ENOUGH {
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

    // Fin de la fenêtre d'observation. Sert aussi de garde-fou si aucune frame
    // n'arrive du tout.
    let quit_on_timeout = mainloop.clone();
    let timer = mainloop.loop_().add_timer(move |_| quit_on_timeout.quit());
    let _ = timer.update_timer(Some(OBSERVE_WINDOW), None);

    mainloop.run();

    let observed = report.borrow();
    Ok(Report {
        frames: observed.frames,
        data_types: observed.data_types.clone(),
        frames_with_cursor_meta: observed.frames_with_cursor_meta,
        first_cursor: observed.first_cursor,
        last_cursor: observed.last_cursor,
        metas_on_first_frame: observed.metas_on_first_frame,
        meta_types_seen: observed.meta_types_seen.clone(),
        meta_params_pushed: observed.meta_params_pushed,
        negotiated_size: observed.negotiated_size,
    })
}

fn print_verdict(r: &Report, metadata_advertised: bool) {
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
        "      métadonnées sur la 1re frame : {} {:?}",
        r.metas_on_first_frame, r.meta_types_seen
    );
    println!(
        "      paramètres SPA_PARAM_Meta acceptés : {}",
        if r.meta_params_pushed { "OUI" } else { "NON" }
    );

    // Diagnostic du mécanisme lui-même, avant tout verdict sur le curseur.
    // La sonde demande VideoCrop et Cursor, et ne demande PAS Header.
    let saw = |name: &str| r.meta_types_seen.iter().any(|t| t == name);
    println!("\n      MÉCANISME DE DEMANDE DE MÉTADONNÉES (témoin de contrôle)");
    println!("      demandées par la sonde : [\"VideoCrop\", \"Cursor\"], PAS \"Header\"");
    if saw("VideoCrop") {
        println!(
            "      -> OPÉRANT. VideoCrop a été demandé et livré. Le mécanisme fonctionne,\n\
             \x20        donc l'absence de Cursor est un refus qui lui est propre."
        );
    } else if saw("Header") {
        println!(
            "      -> INOPÉRANT. VideoCrop demandé et absent, Header non demandé et présent.\n\
             \x20        update_params n'a aucun effet observable : les métadonnées reçues sont\n\
             \x20        celles que le serveur attache de lui-même. Tout verdict sur Cursor est\n\
             \x20        donc sans valeur, et le bug est dans la sonde, pas dans la plateforme."
        );
    } else {
        println!("      -> INDÉTERMINÉ. Ni VideoCrop ni Header reçus, cas non prévu.");
    }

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
        _ if !r.meta_params_pushed => println!(
            "      -> INDÉTERMINÉ. La sonde n'a pas réussi à demander SPA_META_Cursor, donc\n\
             \x20        son absence ne dit rien de la plateforme. Corriger la sonde d'abord."
        ),
        _ if !metadata_advertised => println!(
            "      -> LE PORTAIL N'ANNONCE PAS LE MODE Metadata. Cause identifiée, et ce\n\
             \x20        n'est pas un bug : ce bureau n'implémente simplement pas ce mode.\n\
             \x20        Demander SPA_META_Cursor ne pouvait rien donner.\n\
             \x20        §0.3 de SPEC.md perd son fondement. Replis, du moins coûteux au plus :\n\
             \x20        1. cursor_mode = Embedded, le curseur est composité dans l'image ;\n\
             \x20           l'information reste visible pour le lecteur du tutoriel ;\n\
             \x20        2. placer le repère au centre de la boîte de changement, que le\n\
             \x20           moteur de §4.3.3 calcule déjà pour déclencher la capture ;\n\
             \x20        3. le helper libinput de §17, avec tout ce qu'il coûte."
        ),
        _ => println!(
            "      -> ANNONCÉ MAIS NON LIVRÉ pendant cette fenêtre d'observation.\n\
             \x20        AVANT de conclure, réponds à une question : le pointeur était-il\n\
             \x20        réellement SUR la zone capturée pendant les {} secondes ?\n\
             \x20        Mutter n'a rien à rapporter si le curseur est sur un autre écran,\n\
             \x20        et la zone capturée n'est pas forcément celle de ton terminal.\n\
             \x20        - non, ou tu n'en es pas sûr : relance en amenant le pointeur\n\
             \x20          sur la zone dont la géométrie est affichée plus haut ;\n\
             \x20        - oui, pointeur bien dessus, et toujours 0 : alors c'est une\n\
             \x20          anomalie du compositeur ou du portail, à remonter en amont\n\
             \x20          avant de renoncer au repère de clic.",
            OBSERVE_WINDOW.as_secs()
        ),
    }

    println!("\n      Reporte ces réponses dans SPEC.md annexe B, points 1 et 3.");
}
