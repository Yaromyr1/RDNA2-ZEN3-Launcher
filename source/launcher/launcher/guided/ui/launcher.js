/* The Windows host owns files, input mapping, validation and process state. */
(() => {
  "use strict";
  const $ = selector => document.querySelector(selector);
  const all = selector => [...document.querySelectorAll(selector)];
  const api = (method, params = {}) => window.yao(method, params);
  const steps = ["setup", "controls", "performance", "runtime", "special", "launch"];
  const dimensions = {
    "720p":"1280 × 720", "936p":"1664 × 936", "1080p":"1920 × 1080",
    "1440p":"2560 × 1440", "3440x1440":"3440 × 1440", "5120x1440":"5120 × 1440",
    "2160p":"3840 × 2160", "default":"Game default"
  };
  const renderer = {
    "performance":"Performance", "balanced":"Balanced", "quality":"Quality",
    "native":"Native AA", "ultra-quality":"Ultra quality", "ultra-performance":"Ultra performance",
    "off":"Native"
  };
  const fields = () => all("[data-config]");
  const readValue = (source, key) => key.startsWith("controls.") ? source.controls[key.slice(9)] : source[key];
  const get = key => readValue(settings, key);
  const val = (key, value) => {
    if (key.startsWith("controls.")) settings.controls[key.slice(9)] = value;
    else settings[key] = value;
  };
  const displayName = () => dimensions[settings.resolution] || settings.resolution;
  const renderName = () => settings.fsr === "off" ? "Native · FSR off" : "FSR 4.1 " + renderer[settings.fsr];
  const capName = value => value === "Uncapped" ? value : value + " FPS";
  const element = (tag, text = "", cls = "") => {
    const el = document.createElement(tag);
    el.textContent = text;
    if (cls) el.className = cls;
    return el;
  };

  let model, settings, saved, paths, session, detected, binding;
  let page = 0, reached = 0, onData = false, dirty = false, busy = false;
  let poll, activeRequest = 0, previousScroll = 0;
  let cacheEpoch = 0, cacheCheck = null;

  function sendError(error) {
    featureText($("#problem"), error.message || String(error));
    $("#notice").hidden = false;
  }
  function dismiss() { $("#notice").hidden = true; }

  // Only one operation can write preferences or start/stop the runtime at a time.
  let busyOpen = null;
  async function transact(operation, openButton = null) {
    if (busy || !settings) return;
    dismiss();
    busy = true;
    // Keep the focused Open button in the tab order. transact still blocks repeat activation.
    busyOpen = openButton === document.activeElement ? openButton : null;
    lock();
    try {
      await operation();
    } catch (err) {
      sendError(err);
    } finally {
      busy = false;
      busyOpen = null;
      lock();
    }
  }

  const universal = () => settings.yao_engine === model.choices.yao_engine[0] && ["off","2x"].includes(settings.frame_generation);
  const canRecover = () => settings.frame_generation === "off" && (universal() || settings.early_texture_placement);

  function bufferReason() {
    if (settings.gpu_recovery) return "Turn off Runtime Refresh to use this option.";
    if (settings.yao_engine !== model.choices.yao_engine[1] || !settings.early_texture_placement) return "Select RX 6600 Optimized and enable early texture placement.";
    if (!settings.yao_menu) return "Enable the YAO mod menu in Special Features.";
    if (!settings.direct_graphics || !directAvailable() || settings.profile !== "Series S") return "Requires Direct graphics, Series S, 1080p FSR, RX 6600 and frame generation off.";
    return "";
  }

  let lastCap = "30";
  const squeezing = () => settings.frame_generation === "squeeze";
  const allCosts = () => squeezing() && settings.squeeze_all;
  const hasTarget = () => squeezing() || settings.frame_generation === "adaptive30";
  const assist = () => hasTarget() && (!squeezing() || settings.squeeze_assistance === "adaptive");
  const fixedFG = () => squeezing() && settings.squeeze_assistance === "2x";
  const hasLowerScale = () => squeezing() && settings.fsr === "quality" && settings.resolution === "1080p";
  const assistanceNames = {off:"Real Frames Only", adaptive:"Adaptive FG", "2x":"2× Frame Generation"};
  const frameLabel = () => squeezing()
    ? "Squeezer · " + assistanceNames[settings.squeeze_assistance]
    : fgName(settings.frame_generation);
  const limits = {quality:100, balanced:85, max:70};
  const budget = () => {
    const {stream_budget: streams, card_budget: cards} = model.budgetValues;
    const {family, gpu} = model.sizing;
    if (settings.stream_budget === "Default" && family === "RX 6000" && gpu) {
      const auto = settings.gpu_choice === "Auto" && settings.card_budget === "8 GB GPU";
      const card = auto ? gpu : Number(cards[settings.card_budget] ?? settings.card_budget) || gpu;
      return Math.max(1, Math.min(Number(streams.Default), Math.floor(Math.min(gpu, card) / 3)));
    }
    return streams[settings.stream_budget] || settings.stream_budget;
  };
  const validCap = (value, fg) => /^[1-9][0-9]{0,3}$/.test(value) &&
    Number(value) >= (fg ? 10 : 1) && Number(value) <= (fg ? 240 : 1000);

  function renderCap(disabled) {
    const input = $("#cap"), fg = hasTarget(), free = !fg && settings.fps === "Uncapped";
    const value = fg ? settings.adaptive_fps : settings.fps;
    const parent = $(fg ? "#adaptiveSlot" : "#regularSlot");
    if ($("#capField").parentNode !== parent) parent.append($("#capField"));
    $("#regularSlot").hidden = !$("#regularSlot").childElementCount;
    $("#adaptiveSlot").hidden = !fg;
    $("#capLabel").textContent = fixedFG() ? "Real FPS target" : fg ? "Target FPS" : "Frame-rate cap (FPS)";
    featureText($("#sqName"), squeezing() ? "Frame Rate Squeezer" : "Frame generation");
    $(".sqTag").hidden = !squeezing();
    featureText($("#special .normalOnly .sqIntro"), allCosts()
      ? "Squeezer lowers effects first. Texture cuts start beyond 2,000 game units and slow down as they move closer."
      : squeezing()
      ? "Squeezer keeps object distance at 1× and protects texture detail within 256 game units. Small-object culling stays off."
      : "Choose Adaptive FG for a fixed target, or Frame Rate Squeezer to tune streaming and real FPS first.");
    $("#adaptiveDetailField").hidden = settings.frame_generation !== "adaptive30";
    $("#adaptiveDetail").value = settings.object_detail;
    $("#sqAssistOptions").hidden = !squeezing();
    featureText($("#sqFGHint"), {
      off: "Squeezer tunes real FPS with frame generation off.",
      adaptive: "Squeezer can add generated frames if tuning falls short of the target.",
      "2x": "Squeezer targets real FPS. Frame generation adds a midpoint between eligible real frames."
    }[settings.squeeze_assistance]);
    $("#blurOptions").hidden = !assist();
    $("#blurHint").textContent = settings.disable_motion_blur
      ? "Enable Allow motion blur in Graphics to use this option."
      : settings.fg_blur
        ? "On · 1.5× strength, limit 24. Custom blur settings take priority."
        : "Off · Using game settings. Turn on to soften fast pans before interpolation.";
    $("#sqSettings").hidden = !squeezing();
    $("#sqLowerScaleOptions").hidden = !hasLowerScale();
    $("#sqFactorField").hidden = !allCosts();
    updateSqueezerCurve();
    $("#sqMeter").hidden = !assist() || !validCap(value,true);
    const real = Math.ceil(Number(value)*2/3);
    $("#sqReal").textContent = real + " real FPS minimum";
    $("#sqAssist").textContent = "Up to " + (Number(value)-real) + " generated at target";
    $(".sqTrack i").style.width = (100*real/Number(value)) + "%";
    $("#objectAuto").hidden = !squeezing();
    featureText($("#objectAuto"), allCosts()
      ? "Squeezer controls object distance from 0.25× to 1×. Your manual choice is saved."
      : "Squeezer controls object distance at 1×. Your manual choice is saved.");
    const detail = $("#objectDetail");
    if (allCosts() && !detail.querySelector("[data-auto]")) {
      const automatic = new Option("Automatic (0.25× – 1×)", "");
      automatic.dataset.auto = "true";
      automatic.disabled = true;
      detail.add(automatic);
    }
    if (!allCosts()) detail.querySelector("[data-auto]")?.remove();
    detail.value = allCosts() ? "" : squeezing() ? model.choices.object_detail.find(x => x.includes("(1×)")) : settings.object_detail;
    featureText($("#sqPlan"), "Streaming target " + budget() + " MiB. " +
      (allCosts() ? "Keeps tuning while FPS is below target. Effects and texture bands beyond 2,000 units change first. Nearby textures, object distance and small-object culling change last." : settings.squeeze_floor === "quality" ? "No extra distance or effect reductions." :
      "Effects first. Texture cuts start beyond 2,000 units and retain at least " + limits[settings.squeeze_floor] + "% of the original range.") +
      " Your FSR preset stays fixed.");
    featureText($("#modeLink"), "Frame mode · " + frameLabel() + (fg ? " · " + value + " FPS target" : "") + ".");
    $("#freeWrap").hidden = fg;
    $("#freeCap").checked = free;
    $("#freeCap").disabled = disabled || fg;
    input.disabled = disabled;
    input.min = fg ? "10" : "1";
    input.max = fg ? "240" : "1000";
    input.placeholder = free ? "No limit" : "FPS";
    input.required = !free;
    if (!fg && !free && validCap(value,false)) lastCap = value;
    if (document.activeElement !== input) input.value = free ? "" : value;
    input.setAttribute("aria-invalid", String(!free && !validCap(value,fg)));
  }

  function lock() {
    const running = session.running;
    const disabled = running || busy;
    renderCap(disabled);
    $("#bufferHint").textContent = bufferReason() || "Reduces repeated searches for graphics buffers. Frame pacing can vary.";
    const phoneBlocked = !["off", "2x"].includes(settings.frame_generation);
    $("#phoneHint").textContent =
      phoneBlocked ? "Phone paused. Choose Off or 2× frame generation to use it."
      : "Use the iFruit browser and YouTube with or without the mod menu.";
    const badge = $("#statusBadge");
    badge.textContent = running ? (session.gameReady ? "Running" : "Starting") : busy ? "Working…" : dirty ? "Unsaved" : model.dryRun ? "Test mode" : "Ready";
    badge.toggleAttribute("data-dirty", dirty && !running && !busy);
    document.body.toggleAttribute("data-running", running);
    $("#save").disabled = $("#saveData").disabled = !dirty || disabled;
    $("#dataButton").disabled = busy;
    $("#updates").disabled = busy;
    $("#modsBtn").disabled=disabled;
    $("#start").disabled = disabled;
    $("#quickReview").disabled = busy;
    $("#quickReview").hidden = $("#gameTitle").hidden;
    $("#cpuMode").disabled = disabled;
    $("#rxBudgets").hidden = universal();
    $("#autoBudget").hidden = !universal();
    $('#cpuMode option[value="limited"]').disabled = !model.cpuThreads;
    $("#stop").hidden = !running;
    $("#refreshRuntime").hidden = !running || !session.canRefresh;
    $("#refreshRuntime").disabled = busy || !session.canRefresh || session.refreshCooldown > 0;
    $("#resetPreset").disabled = disabled || !settings.graphics_preset;
    const preplay=session.pipelinePrep?.state==="preplay";
    $("#stop").disabled = busy || !(session.gameReady || preplay);
    $("#stop").textContent=preplay?"Cancel preparation":"Stop game";
    $("#start").hidden = running;
    $("#saveNote").textContent = running ? "Close the game to edit settings." :
      dirty ? "Save changes or start the game to keep these settings." : "Settings are stored with the launcher.";
    const optimized = !phoneBlocked && settings.yao_engine === model.choices.yao_engine[1];
    $("#engineHint").textContent = phoneBlocked
      ? "Your frame mode chooses the game software automatically. Select Off or 2× in Special Features to change it here."
      : optimized ? "Experimental RX 6600 optimizations. Frame generation pauses early texture placement." : "Compatibility mode with automatic memory budgets. RX-specific tuning is paused.";
    const advancedLocked = squeezing();
    const streamOption = $('#streamBudget option[value="Default"]');
    if (streamOption) streamOption.textContent = squeezing() && model.sizing.family === "RX 6000" && model.sizing.gpu
      ? "Auto · RX 6000" : model.budgetValues.stream_budget.Default + " MiB";
    const cardOption = $('#gpuBudget option[value="8 GB GPU"]');
    if (cardOption) cardOption.textContent = squeezing() && model.sizing.family === "RX 6000" && model.sizing.gpu && settings.gpu_choice === "Auto"
      ? "Auto · " + model.sizing.gpu + " MiB" : "8 GB GPU · " + model.budgetValues.card_budget["8 GB GPU"] + " MiB";
    $("#advancedGraphics").classList.toggle("squeezerLocked", advancedLocked);
    featureText($("#advancedLockLabel"), " · Read only with Squeezer");
    featureText($("#advancedLockHint"), $("#advancedLockHint").textContent);
    featureText($("#streamHint"), squeezing()
      ? "Squeezer streaming target · " + budget() + " MiB. " + (model.sizing.family === "RX 6000" && model.sizing.gpu && settings.stream_budget === "Default" ? "Sized for this card. Custom MiB values override automatic sizing." : "Both modes use the same budget.")
      : "Squeezer uses the detected RX 6000 memory budget to size default streaming.");
    $("#advancedLockLabel").hidden = !advancedLocked;
    $("#advancedLockHint").hidden = !advancedLocked;
    $("#sqChoice .sqJump").hidden = !advancedLocked;
    $("#advancedIntro").hidden = advancedLocked;
    $("#resetAdvanced").disabled = disabled || advancedLocked || !all("#advancedGraphics select:not(#textureReserve)").some(el => model.profileKeys.includes(el.dataset.config));
    for(const b of all("[data-family],[data-look],#resetPol,#resetPolGraphics")) b.disabled=disabled;
    for (const el of fields()) {
      const field = el.dataset.config;
      el.disabled = disabled || (field === "squeeze_floor" && allCosts()) || (field === "squeeze_factor" && !allCosts()) || (field === "object_detail" && squeezing()) || (field === "fg_blur" && (!assist() || settings.disable_motion_blur)) || (field==="pol_floor" && !["Adaptive","2x"].includes(polFG())) ||
        (field==="pol_texture" && settings.pol_fg==="Squeezer") ||
        (field==="pol_cpu_mode" && !model.hardware.zen3) ||
        (field==="pol_squeeze_population" && !settings.pol_menu) ||
        (field==="squeeze_population" && !settings.yao_menu) ||

        (field==="pol_invert" && !settings.pol_native) || (field === "pol_output" && settings.pol_scale.startsWith("FSR"))
        || (field === "buffer_lookup" && !!bufferReason()) || (field.endsWith("_density") && !(settings.polaris ? settings.pol_menu : settings.yao_menu)) || (field === "yao_engine" && phoneBlocked)
        || (["gpu_recovery","recovery_auto","recovery_key"].includes(field) && (!canRecover() || (field !== "gpu_recovery" && !settings.gpu_recovery)))
        || (field === "long_session_memory" && (!optimized || !settings.early_texture_placement || settings.frame_generation !== "off" || settings.profile !== "Series S" || settings.resolution !== "1080p"))
        || (field === "early_texture_placement" && (!optimized || settings.frame_generation !== "off"))
        || (field === "adaptive_texture_cache" && !optimized)
        || (field === "texture_cache_reserve" && (!optimized || !settings.adaptive_texture_cache))
        || (el.closest("#advancedGraphics") && !el.closest("#textureCacheOptions") && (advancedLocked || !model.profileKeys.includes(field))) || (field === "phone_systems" && phoneBlocked) || (field === "amd_antilag" && universal()) || (["amd_antilag","gpu_profiler"].includes(field) && settings.frame_generation !== "off") || (field === "hair_gpu_memory_budget" && !model.hasHairSetting) || (field === "frame_generation" && settings.fsr === "off");
      if (el.dataset.mib) customField(el).disabled = el.disabled;
    }
    for (const btn of all("[data-pick],[data-default],#resetDefaults,#useDisplay,[data-bind]")) {
      btn.disabled = disabled;
    }
    for (const btn of all("[data-go]")) btn.disabled = busy || Number(btn.dataset.go) > reached;
    for (const btn of all("[data-next],#detect,#refreshSaves,#editInstall,#returnFromData,button[type=submit]")) btn.disabled = busy;
    $("#refreshCache").disabled = busy || cacheDraft();
    for (const btn of all("[data-open]")) {
      const field = btn.dataset.open;
      const cache = field === "shader_path" || field === "pipeline_path";
      const changed = (cache && settings.polaris !== saved.polaris)
        || ((field === "game_dir" || (cache && !settings.polaris)) && settings[field] !== saved[field]);
      const keepFocus = busy && btn === busyOpen && !changed && !!paths[field];
      btn.disabled = (busy && !keepFocus) || changed || !paths[field];
      if (keepFocus) btn.setAttribute("aria-disabled", "true");
      else btn.removeAttribute("aria-disabled");
      btn.title = changed ? "Save the new folder before opening it." : paths[field] || "";
    }
  }

  function showPage(which, focus = true) {
    if (onData && which !== "myData") clearCacheCheck();
    onData = which === "myData";
    if (onData) cacheSummary();
    document.body.toggleAttribute("data-my-data", onData);
    if (!onData) {
      page = Number(which);
      reached = Math.max(page, reached);
    }
    const current = onData ? which : steps[page];
    for (const section of all(".page")) section.hidden = section.id !== current;
    updateSqueezerCurve();
    updatePolCurve();
    all(".steps [data-go]").forEach((button, index) => {
      if (index === page && !onData) button.setAttribute("aria-current", "step");
      else button.removeAttribute("aria-current");
      button.toggleAttribute("data-complete", index < page);
      button.querySelector(".stepnum").textContent = String(index + 1);
    });
    $("#dataButton").setAttribute("aria-expanded", String(onData));
    $("#stepCount").textContent = "Step " + (page + 1) + " of " + steps.length;
    $("#stepProgress").value = page + 1;
    $("#progressText").textContent = onData ? "My Data" : all(".steps b")[page].textContent;
    window.YaoHelp.close();
    if (focus) {
      $("#" + current + " h1").focus({preventScroll:true});
      window.scrollTo(0, 0);
    }
    lock();
  }

  let folderValidation = 0;
  let folderTimer;

  function showGameCard(verified) {
    $("#gameCard").toggleAttribute("data-verified", verified);
    $("#launcherArtwork").hidden = $("#launcherCard").hidden = verified;
    const art = $("#gameArtwork");
    if (verified && !art.hasAttribute("src")) art.src = "/vice-sunset.png";
    art.hidden = $("#gameTitle").hidden = !verified;
    $("#quickReview").hidden = !verified;
  }

  async function checkFolder({passive = false, navigateOnError = !passive} = {}) {
    clearTimeout(folderTimer);
    const request = ++folderValidation;
    const candidate = settings.game_dir;
    const input = $("#folder");
    if (passive && !candidate.trim()) return false;
    try {
      if (!candidate.trim()) throw new Error("Choose a game folder before continuing.");
      const {path} = await api("validate", {game_dir: candidate});
      if (request !== folderValidation || candidate !== settings.game_dir) return false;
      if (!passive && path !== candidate) {
        input.value = settings.game_dir = path;
        changed();
      }
      $("#folderError").hidden = true;
      input.removeAttribute("aria-invalid");
      showGameCard(true);
      return true;
    } catch (err) {
      if (request !== folderValidation || candidate !== settings.game_dir) return false;
      showGameCard(false);
      if (navigateOnError) showPage(0);
      $("#folderError").textContent = err.message;
      $("#folderError").hidden = false;
      input.setAttribute("aria-invalid", "true");
      if (navigateOnError) requestAnimationFrame(() => input.focus());
      return false;
    }
  }

  function folderEdited() {
    folderValidation++;
    clearTimeout(folderTimer);
    showGameCard(false);
    $("#folderError").hidden = true;
    $("#folder").removeAttribute("aria-invalid");
    reached = 0;
  }

  // A shortcut only moves the user to the selector. Forward navigation
  // normally saves edits, so keep this path separate from Next.
  function openSqueezer(event) {
    event.preventDefault();
    event.stopPropagation();
    if (busy || !settings) return;
    const dialog = event.currentTarget.closest("dialog[open]");
    window.YaoHelp.close();
    if (dialog) dialog.close();
    transact(async () => {
      if (!session.running && page === 0 && !await checkFolder()) return;
      showPage(steps.indexOf("special"), false);
      requestAnimationFrame(() => {
        if ($("#special").hidden) return;
        const panel = $(settings.polaris ? "#special .polOnly .squeezePanel" : "#special .normalOnly .squeezePanel");
        const select = $(settings.polaris ? "#pol_fg" : "#fg");
        const target = select.disabled ? $(settings.polaris ? "#polSqName" : "#sqName") : select;
        target.focus({preventScroll:true});
        panel.scrollIntoView({block:"start"});
        panel.toggleAttribute("data-jump", true);
        target.addEventListener("blur", () => panel.removeAttribute("data-jump"), {once:true});
      });
    });
  }

  function shortcut() {
    const button = $("#squeezerShortcut").content.firstElementChild.cloneNode(true);
    // Discard indentation so textContent stays identical for status refreshes.
    button.replaceChildren(button.querySelector("svg"));
    button.addEventListener("click", openSqueezer);
    return button;
  }

  // Keep names, option values and user data as plain text. Decorate
  // only launcher copy and preserve focused links across status polls.
  function featureText(node, text) {
    const enabled = settings && /\bSqueezer\b/i.test(text);
    if (node.textContent === text && !!node.querySelector(".sqJump") === enabled) return;
    if (!enabled) { node.textContent = text; return; }
    const parts = text.split(/(\bSqueezer\b)/i);
    node.replaceChildren(...parts.map((part, index) => {
      if (index % 2 === 0) return part;
      const mention = element("span", part, "sqMention");
      mention.append(shortcut());
      return mention;
    }));
  }

  function navigate(target) {

    transact(async () => {
      if (!session.running && page === 0 && target > 0 && !await checkFolder()) return;
      if (!session.running && target > page && dirty) await persist();
      showPage(target);
    });
  }

  function list(id, rows) {
    if (id === "#launchSummary") {
      const keys = settings.polaris
        ? ["Output", "Upscaler", "Input", "Base cap", "Frame generation", "Traffic"]
        : ["Output", "Graphics", "Primary input", "Frame cap", "Frame generation", "CPU mode", "Pipeline workers", "Traffic"];
      const labels = {"Primary input":"Controls", Input:"Controls", Output:"Screen", "Frame cap":"Frame rate", "Frame generation":"Frame mode"};
      const values = new Map(rows);
      const essentials = keys.map(k => [labels[k] || k, values.get(k)]);
      list("#reviewEssentials", essentials);
    }
    $(id).replaceChildren(...rows.flatMap(([title, value]) => {
      const cell = element("dd", value ?? "Unavailable");
      if (title === "Frame mode" || title === "Frame generation") featureText(cell, cell.textContent);
      return [element("dt", title), cell];
    }));
  }

  function hardware(hw) {
    list("#hardwareData", [["Physical cores",hw.cores],["Platform",hw.os], ["Processor",hw.cpu], ["Logical processors",hw.threads],
      ["System RAM",hw.ram], ["Graphics",hw.gpu], ["Dedicated VRAM",hw.vram], ["Display",hw.display]]);
    const clean = value => String(value).replace(/[ x×]/gi, "");
    detected = (model.choices.resolution || []).find(key =>
      key !== "default" && clean(dimensions[key]) === clean(hw.display));
    $("#displayHint").textContent = hw.display ? "Windows display • " + hw.display : "Windows could not read the display size.";
    $("#useDisplay").hidden = !detected || settings.resolution === detected;
  }

  function cpuPlan() {
    const mode = settings.frame_generation;
    const automatic = mode !== "off";
    const canHybrid = mode === "adaptive30" && model.rx6600 &&
      settings.resolution === "1080p" && settings.fsr !== "off" && !settings.polaris;
    const chosen = settings.direct_graphics ? "direct" : settings.hybrid_graphics ? "hybrid" : "standard";
    const manualHybrid = chosen === "hybrid" && directAvailable() &&
      settings.early_texture_placement && settings.gpu_recovery;
    const automaticName = canHybrid ? "Hybrid" : "Standard";
    let name, why;
    if (settings.lower_cpu) {
      name = "Limited threads";
      why = "Uses " + model.cpuThreads + " of " + model.hardware.threads +
        " CPU threads. This overrides automatic selection and may lower FPS.";
    } else if (automatic) {
      name = automaticName;
      why = canHybrid ? "Adaptive FG prepares textures early to reduce long pauses. All six FSR presets work at 1080p on the RX 6600."
        : squeezing() ? "Squeezer uses Standard for steadier frame delivery while it adjusts texture detail."
        : mode === "2x" ? "2× uses the standard graphics workers to share the load."
        : "Adaptive FG uses Standard here. Automatic Hybrid requires a detected RX 6600 and 1080p with FSR.";
    } else if (manualHybrid) {
      name = "Hybrid";
      why = "Prepares textures early. Pressing the left trigger briefly changes how the CPU shares work, including when braking.";
    } else if (chosen === "direct" && directAvailable()) {
      name = "Direct graphics";
      why = "Processes graphics commands with fewer extra CPU threads.";
    } else {
      name = "Standard";
      why = chosen === "hybrid" ? "Hybrid needs RX 6600 Optimized, 1080p with FSR, YAO Menu, early texture placement and Runtime Refresh."
        : chosen === "direct" ? "Direct needs RX 6600 Optimized, YAO Menu and 1080p with FSR."
        : "Separate CPU threads share the graphics work.";
    }
    return {automatic, automaticName, chosen, name, why};
  }

  function showCPUPlan(plan) {
    const {automatic, automaticName, chosen, name, why} = plan;
    const select = $("#cpuMode");
    for (const opt of select.options) {
      if (opt.value === "limited") continue;
      opt.hidden = (opt.value === "autoFG") !== automatic;
      opt.disabled = opt.hidden || (opt.value === "hybrid" && !directAvailable()) ||
        (opt.value === "direct" && universal());
      if (opt.value === "autoFG") opt.textContent = "Automatic · " + automaticName;
    }
    select.value = settings.lower_cpu ? "limited" : automatic ? "autoFG" : chosen;
    const note = automatic && !settings.lower_cpu
      ? " Turn frame generation off to use your saved CPU choice." : "";
    featureText($("#cpuHint"), name + " for this launch. " + why + note);
    $("#fgCPUName").textContent = "CPU mode · " + name + (automatic && !settings.lower_cpu ? " (automatic)" : "");
    featureText($("#fgCPUWhy"), why);
    featureText($("#workerHint"), "Used mainly during loading. Idle workers wait. Squeezer keeps this count fixed.");
  }

  function directAvailable() {
    return !universal() && settings.yao_menu && settings.resolution === "1080p" && settings.fsr !== "off" && model.choices.fsr.includes(settings.fsr)
      && settings.frame_generation === "off" && /RX 6600$/i.test(model.hardware.gpu || "");
  }

  const cacheKeys = ["shader_path", "pipeline_path"];
  const cacheSelectionPending = () => settings.polaris !== saved.polaris;
  const cachePathPending = key => cacheSelectionPending() ||
    (!settings.polaris && settings[key] !== saved[key]);
  const cacheDraft = () => cacheKeys.some(cachePathPending);
  const cacheFamily = () => settings.polaris ? "RX 500" : "RX 6000";
  const cacheAuthority = () => saved.polaris ? "fixed_launcher_layout" : "configured_location";

  function clearCacheCheck() {
    cacheEpoch += 1;
    cacheCheck = null;
  }

  function matchesCacheScope(scope) {
    return scope && Number.isSafeInteger(scope.revision) && scope.revision > 0 &&
      scope.polaris === saved.polaris && scope.path_authority === cacheAuthority() &&
      cacheKeys.every(key => scope[key] === paths[key]);
  }

  function writeCacheText(selector, text, hideWhenEmpty = false) {
    const target = $(selector);
    if (target.textContent !== text) target.textContent = text;
    if (hideWhenEmpty) target.hidden = !text;
  }

  const folderNote = state => ({
    directory:"", missing:"Folder not created yet.", linked:"Linked folder not inspected.",
    wrong_type:"The cache location isn't a folder.", game_location:"Cache location points inside the game installation.",
    not_local:"Configured location not inspected.", unavailable:"Couldn't read the cache status.",
  })[state] ?? "Cache status unavailable.";
  const fileBytes = fact => fact?.state === "file" && Number.isSafeInteger(fact.bytes) && fact.bytes >= 0 ? fact.bytes : null;
  const displayBytes = bytes => bytes >= 1048576 ? (bytes / 1048576).toFixed(1) + " MiB" :
    bytes >= 1024 ? (bytes / 1024).toFixed(1) + " KiB" : bytes + " B";
  const fileDetail = fact => fileBytes(fact) !== null ? displayBytes(fileBytes(fact)) :
    fact?.state === "missing" ? "not found" : "not inspected";

  function shaderStatus(shaders) {
    if (shaders.folder_state !== "directory") return folderNote(shaders.folder_state);
    const loose = shaders.loose_files === "present", bytes = fileBytes(shaders.pack);
    if (bytes === 0) return (loose ? "Loose translations found. " : "") + "Shader pack empty (0 B).";
    if (bytes > 0) return "Shader pack found \u00b7 " + displayBytes(bytes) + ".";
    if (loose) return "Loose translations found.";
    if (shaders.loose_files === "none_found" && (!shaders.pack || shaders.pack.state === "missing"))
      return "No translation files found in the checked locations.";
    return "Couldn't read the full shader cache status.";
  }

  function pipelineStatus(pipelines, catalog, polaris) {
    if (pipelines.folder_state !== "directory") return [folderNote(pipelines.folder_state), ""];
    const files = pipelines.files || {};
    if (!polaris) {
      if (Object.values(files).some(fact => fileBytes(fact) > 0) || pipelines.native_blob_files === "present")
        return ["Pipeline files found; contents not verified.", ""];
      const fullyChecked = pipelines.native_blob_files === "none_found" &&
        Object.values(files).every(fact => fact?.state === "file" || fact?.state === "missing");
      return [fullyChecked ? "No nonempty pipeline files found in the checked locations." :
        "Couldn't read the full pipeline cache status.", ""];
    }
    const recipes = files["known-pipelines.bin"];
    const details = "known-pipelines.bin: " + fileDetail(recipes) + " \u00b7 known-shaders.bin: " + fileDetail(catalog);
    if (fileBytes(recipes) > 0 && fileBytes(catalog) > 0) return ["Catalog files found; contents not verified.", details];
    if (![recipes,catalog].every(fact => fact?.state === "file" || fact?.state === "missing"))
      return ["Couldn't read the full learned catalog status.", details];
    if (recipes.state === "missing" && catalog.state === "missing")
      return [(fileBytes(pipelines.starter) !== null ? "Priority list present. " : "") +
        "No learned pipeline catalog yet.", details];
    return ["Learned catalog incomplete.", details];
  }

  function paintCacheStatus() {
    const observation = cacheCheck?.observation;
    let status = "Refresh to check the saved cache folders.", shader = "", pipelines = "", detail = "";
    if (cacheDraft()) status = cacheSelectionPending() ? "Save the runtime selection to see its cache folders." : "Save the cache location changes first.";
    else if (cacheCheck?.phase === "checking") status = "Checking cache status\u2026";
    else if (cacheCheck?.phase === "unavailable") status = "Cache status is not available in this launcher copy.";
    else if (cacheCheck?.phase === "stale") status = "The saved cache locations changed. Refresh cache status.";
    else if (cacheCheck?.phase === "error") status = "Couldn't read the cache status.";
    else if (observation && matchesCacheScope(cacheCheck.scope)) {
      shader = shaderStatus(observation.shaders);
      [pipelines, detail] = pipelineStatus(observation.pipelines, observation.shaders.catalog, saved.polaris);
      const checked = [observation.shaders,observation.pipelines].some(folder =>
        folder.folder_state === "directory" || folder.folder_state === "missing");
      status = checked ? "Checked " + cacheCheck.time : "Cache status could not be checked.";
    }
    writeCacheText("#cacheObservation", status);
    writeCacheText("#shaderInventory", shader, true);
    writeCacheText("#pipelineInventory", pipelines, true);
    writeCacheText("#pipelineInventoryDetail", detail, true);
  }

  function cacheSummary() {
    const pol = settings.polaris, switched = cacheSelectionPending();
    const pipeline = $("#pipelinePath"), shader = $("#shaderPath");
    pipeline.readOnly = shader.readOnly = pol;
    writeCacheText("#cacheFamily", cacheFamily());
    writeCacheText("#cacheHelp", pol ? "Fixed cache folders for this launcher copy. Your RX 6000 folder choices stay unchanged." :
      "These are your saved cache locations. Changes apply at the next launch; existing files stay in place.");
    if (pol) {
      pipeline.value = switched ? "" : paths.pipeline_path;
      shader.value = switched ? "" : paths.shader_path;
    }
    pipeline.placeholder = switched ? "Save runtime selection" : saved.pipeline_path && !pol ? "Launcher default" : paths.pipeline_path;
    shader.placeholder = switched ? "Save runtime selection" : saved.shader_path && !pol ? "Launcher default" : paths.cache_root;
    for (const key of cacheKeys) {
      const target = key === "pipeline_path" ? "#pipelineHint" : "#shaderHint";
      writeCacheText(target, switched ? "Save the runtime selection to see its cache folders." :
        cachePathPending(key) ? "Save to apply this location." : paths[key] || "Not set");
    }
    paintCacheStatus();
  }

  async function readCacheCheck(data, epoch) {
    const scope = data.cache_scope;
    if (!onData || epoch !== cacheEpoch || cacheDraft()) return;
    if (!matchesCacheScope(scope)) {
      cacheCheck = {phase:scope ? "stale" : "unavailable"};
      paintCacheStatus();
      return;
    }
    const current = () => onData && epoch === cacheEpoch && !cacheDraft() && matchesCacheScope(scope);
    cacheCheck = {phase:"checking",scope};
    paintCacheStatus();
    try {
      const result = await api("cache_inventory", {revision:scope.revision});
      if (!current()) return;
      if (result?.state === "stale" || result?.revision !== scope.revision) cacheCheck = {phase:"stale"};
      else {
        const observed = result.inventory;
        const valid = result.state === "ready" && observed?.path_authority === scope.path_authority &&
          observed?.runtime_use_verified === false && observed.shaders?.path === scope.shader_path &&
          observed.pipelines?.path === scope.pipeline_path;
        cacheCheck = valid ? {phase:"checked",scope,observation:observed,time:new Date().toLocaleTimeString([], {hour:"numeric",minute:"2-digit"})} :
          {phase:"error"};
      }
    } catch {
      if (!current()) return;
      cacheCheck = {phase:"error"};
    }
    paintCacheStatus();
  }

  function loadCacheData() {
    return transact(async () => {
      clearCacheCheck();
      const epoch = cacheEpoch;
      const data = await api("data");
      if (!onData || epoch !== cacheEpoch) return;
      dataFiles(data);
      void readCacheCheck(data, epoch);
    });
  }

  const scales = {"native":1, "ultra-quality":.77, quality:2/3, balanced:.58,
                  performance:.5, "ultra-performance":1/3};
  // Frame-time anchors in ms. 1080p RX 6600 log medians inform native
  // and UQ. Blend Quality through UP with uncapped R2 drives. Avoid
  // treating every frame as pixel-bound at very low render scales.
  const referenceMs = [
    [0,31.5], [scales["ultra-performance"]**2,33.2],
    [.5**2,34.1], [.58**2,35.7], [(2/3)**2,37],
    [.77**2,39.5], [1,50.5], [4*(2/3)**2,64.5]
  ];
  function referenceCost(input, output) {
    const i = referenceMs.findIndex(([px])=>px>=input);
    const end = i===-1 ? referenceMs.length-1 : Math.max(1,i);
    const [x0,y0]=referenceMs[end-1], [x1,y1]=referenceMs[end];
    // 1440p and 4K Quality each have only one useful session.
    const shading = y0 + (input-x0) * (y1-y0)/(x1-x0);
    return Math.max(31.5,shading + 6*(output-1));
  }

  function fpsRange(spec, resolution, mode, profile) {
    const [w,h] = dimensions[resolution].split(" × ").map(Number);
    const output = w*h / (1920*1080);
    const internal = output * scales[mode]**2;
    const ms = referenceCost(internal,output);
    // Approximate busy streets and lighter scenes separately, leaving
    // the CPU contribution independent of GPU speed. These bounds are
    // estimates for 5700-class CPUs, not enforced limits or percentiles.
    const seriesX = profile === "Series X";
    const uncertainty = (spec.mobile || spec.speed<.6 ? .10 : 0)
                      + (seriesX ? .06 : 0);
    function estimate(cpu, factor) {
      const gpu = Math.sqrt(Math.max(0,(ms*factor)**2 - cpu**2));
      return 1000 / Math.hypot(cpu, gpu * (seriesX ? 1.16 : 1) / spec.speed);
    }
    const low = Math.floor(estimate(33,1.29) * (1-uncertainty));
    const high = Math.ceil(estimate(18,.84) * (1+uncertainty));
    return Math.max(1,low) + "–" + Math.max(2,high);
  }

  function polCardGuide() {
    if (!settings.polaris) return;
    const detected = model.polDetected;
    const chosen = settings.pol_card === "Auto" ? detected : settings.pol_card;
    $("#polDetected").textContent = "Detected · " + (detected || model.hardware.gpu || "Unknown GPU");
    $("#polCardWarning").hidden = settings.pol_card === "Auto" || detected === chosen;
    const preset = model.polPresets[settings.pol_card];
    const startingPoint = preset.pol_output.endsWith("720") ? "720p" : preset.pol_output.replace("x", " × ");
    $("#polPresetHint").textContent = "Recommended graphics · " + startingPoint + " · " + preset.pol_texture + " px texture limit.";
    $("#polRecommendedLook").textContent = startingPoint + " · tuned for this card";
    const table = $("#polFPSTable");
    if (table.tHead.rows.length) return;
    const head = element("tr");
    for (const label of ["Render mode","720p","936p","1080p"]) {
      const cell = element("th",label);
      cell.scope = "col";
      head.append(cell);
    }
    table.tHead.append(head);
    for (const mode of model.choices.pol_scale) {
      const row = element("tr");
      const label = element("th",mode);
      label.scope = "row";
      row.append(label,element("td"),element("td"),element("td"));
      table.tBodies[0].append(row);
    }
  }

  let estimateKey;
  function cardGuide() {
    polCardGuide();
    const name = settings.graphics_preset, spec = model.cardSpecs[name];
    const key = JSON.stringify([name, settings.resolution, settings.fsr, settings.profile,
      settings.frame_generation, settings.squeeze_assistance, settings.fps, model.hardware.gpu, model.detectedCard,
      settings.polaris, !!settings.graphics_presets[name]]);
    if (key === estimateKey) return;
    estimateKey = key;
    featureText($("#baseNote"),$("#baseNote").textContent);
    featureText($("#helpSqueeze"),"Squeezer");
    const detectedName = model.detectedCard;
    const mismatch = name && detectedName && detectedName !== name;
    $("#cardDetected").textContent = "Detected • " + (model.hardware.gpu || "Unknown GPU");
    $("#cardDetected").classList.toggle("mismatch",!!mismatch);
    $("#cardGuide").hidden = !spec || settings.polaris;
    const reset = model.recommended;
    $("#defaultsHint").textContent = "System defaults · " + (reset.graphics_preset || "YAO Universal") +
      " · " + reset.resolution + " · " + (reset.fsr === "off" ? "Native" : "FSR " + renderer[reset.fsr]);
    $("#confirmDefaults .intro").textContent = "Restore " + (reset.graphics_preset || "YAO Universal") +
      " with " + reset.profile + ", " + reset.resolution + " and " + renderer[reset.fsr] +
      ". Reset advanced graphics and pipelines, set a 30 FPS cap and turn off frame generation and Runtime Refresh." +
      (reset.direct_graphics ? " Enable Direct graphics, CPU buffer lookup and 50% traffic." : "");
    if (!spec) return;
    const mode = settings.fsr === "off" ? "native" : settings.fsr;
    const res = settings.resolution;
    const columns = ["720p","1080p","1440p","2160p"];
    if (res !== "default" && !columns.includes(res)) {
      columns.splice(res === "936p" ? 1 : 3,0,res);
    }
    const label = r => r === "2160p" ? "4K" : r.replace("x","×");
    const profile=settings.profile;
    const range = (r,m) => fpsRange(spec,r,m,profile);
    $("#cardPicked").textContent = "Radeon " + name + " selected";
    $("#estimateMode").textContent = [profile, res === "default" ? "Game default" : label(res),
      renderName(),settings.graphics_presets[name] ? "Customized" : null].filter(Boolean).join(" · ");
    $("#estimateValue").textContent = res === "default" ? "Choose a resolution" :
      range(res,mode) + " FPS";
    const warnings = [];
    if (mismatch) warnings.push("This estimate is for " + name + ". Your detected card is " + detectedName + ".");
    else if (!detectedName) warnings.push("Check that the selected model matches your GPU.");
    if (spec.speed < .6 || profile === "Series X" && spec.speed < 1)
      warnings.push("Limited VRAM may cause stalls or prevent loading. Ranges assume the game runs.");
    if (settings.frame_generation !== "off")
      warnings.push("Active frame mode · " + frameLabel() + ". Your FPS may differ.");
    else if (settings.fps !== "Uncapped") warnings.push("Your current cap is " + settings.fps + " FPS.");
    $("#cardWarning").hidden = !warnings.length;
    featureText($("#cardWarning"),warnings.join(" "));
    const head=element("tr"), rows=[];
    for (const column of ["FSR mode",...columns]) {
      const cell=element("th",label(column));
      cell.scope="col";
      head.append(cell);
    }
    for (const m of Object.keys(scales)) {
      const row=element("tr");
      const title=element("th",m==="native" && settings.fsr==="off" ? "Native · off" : renderer[m]);
      title.scope="row";
      row.append(title);
      for (const r of columns) {
        const td=element("td",range(r,m));
        if (r===res && m===mode) {
          td.className="pickedRange";
          td.setAttribute("aria-current","true");
        }
        row.append(td);
      }
      rows.push(row);
    }
    $("#fpsTable thead").replaceChildren(head);
    $("#fpsTable tbody").replaceChildren(...rows);
    const reference = name==="RX 6600" && res==="1080p" && profile==="Series S";
    const weak = spec.mobile || spec.speed < .6 || profile==="Series X" || res!=="1080p";
    const basis = reference ? "RX 6600 reference" : weak ? "Lower-confidence projection" : "Cross-card projection";
    $("#projection").textContent = basis + " · Ryzen 7 5700 and 32 GB RAM. Based on earlier RX 6600 logs. Other cards, Series X and most resolutions are modeled." +
      (spec.mobile ? " Laptop power limits vary." : "");
    $("#estimateBasis").textContent = "The reference uses RX 6600 gameplay logs and drive tests. Most samples were at 1080p. Some sessions used a 30 FPS cap or launcher optimizations. Only one usable Quality log was available at each of 1440p and 4K. The ranges approximate busy and lighter scenes, not guaranteed minimums or averages.";
    $("#estimateScale").textContent = "Other cards use approximate relative GPU speed with a separate CPU cost. A faster GPU or lower FSR resolution may do little in CPU-heavy streets. Series X is modeled with extra rendering work. Actual performance varies with the game build, traffic, drivers and memory pressure.";
  }

  function densityDescription(field) {
    const enabled=settings.polaris ? settings.pol_menu : settings.yao_menu;
    const value=settings[(settings.polaris ? "pol_" : "")+field];
    return enabled && value !== "100" ? value+"% at launch" : "Game default";
  }

  const polFG = () => settings.pol_fg === "Squeezer" ? settings.pol_assistance : settings.pol_fg;
  const polRenderName = mode => mode.startsWith("FSR ") ? mode.replace("FSR ", "FSR 3.1 ") : mode;
  function updateSqueezerCurve() {
    window.YaoSqueezerCurve.update(settings.squeeze_factor,
      !settings.polaris && squeezing() && !onData && steps[page] === "special",
      settings.adaptive_fps, settings.squeeze_population && settings.yao_menu,
      allCosts() ? "all" : settings.squeeze_floor);
  }
  function updatePolCurve() {
    const preview = $("#polSqPreview");
    const enabled = settings.polaris && settings.pol_fg === "Squeezer";
    preview.hidden = $("#polSqueezeSettings").hidden = !enabled;
    const target = Math.min(+settings.pol_target, +settings.pol_cap || Infinity);
    window.YaoPolarisSqueezerCurve.update(settings.pol_squeeze_factor,
      enabled && preview.open && !onData && steps[page] === "special", target,
      settings.pol_squeeze_population && settings.pol_menu, "all");
  }

  function summary() {
    cardGuide();
    const pol = settings.polaris;
    $("#setup .intro").firstChild.textContent = pol ? "Review your RX 500 settings and confirm the " : "Choose your card and profile, then confirm the ";
    $("#installLocation").textContent = settings.game_dir || "Not set";
    cacheSummary();
    $("#standardOptions").hidden = pol;
    document.body.classList.toggle("polaris",pol);
    const family = pol ? "RX 500" : "RX 6000";
    $(".brand small").textContent = pol ? model.polName : family + " series";
    for (const e of all(".polOnly")) e.hidden=!pol;
    for (const e of all(".normalOnly")) e.hidden=pol;
    for (const b of all("[data-family]")) b.setAttribute("aria-pressed",String(settings.gpu_choice===b.dataset.family));
    const h=model.hardware,p=model.sizing;
    $("#autoName").textContent=(p.family==="RX 500" && model.polDetected ? model.polDetected : p.family) + " detected";
    $("#gpuName").textContent=h.gpu+" · "+h.vram+" VRAM";
    $("#cpuInfo").textContent=h.cpu+" · "+h.cores+" cores / "+h.threads+" threads · "+h.ram+" RAM";
    featureText($("#recommend"), (settings.gpu_choice!=="Auto" && p.family!==settings.gpu_choice ? "Manual override · " : "")+
      family + " · " + (pol ? "Series S · "+p.workers+" automatic pipeline workers" :
        universal() ? "Automatic memory budgets" : ["off","2x"].includes(settings.frame_generation)
          ? "Optimized profile" : squeezing() ? frameLabel() : "Experimental frame generation"));
    $("#kbmPanel").hidden=settings.input_mode==="Controller";
    $("#padPanel").hidden=settings.input_mode==="Keyboard and mouse";
    for (const btn of all("#bindings [data-bind]")) btn.parentElement.hidden=pol && !(btn.dataset.bind.slice(9) in model.polBindings);

    $("#performance .intro").textContent=pol ? "Start with Recommended. Choose an FSR preset when you want a 1080p picture." : "Choose how much detail the game draws. Try Balanced first if you’re unsure.";
    updatePolCurve();
    $("#setupForm button[type=submit]").textContent = "Next · Controls →";
    if (settings.input_mode==="Use runtime setting") {
      $('[name=inputType][value="Automatic"]').checked=pol;
      $('[name=inputType][value="Use runtime setting"]').checked=!pol;
    }
    for(const k of ["pol_vram","pol_stream","pol_workers","pol_memory"]){
      const option=Array.from($("#"+k).options).find(o=>o.value==="Auto");
      if(option)option.textContent="Auto (default)";
    }
    for (const el of all("#launch [data-config],#gameExtras [data-config]")) el.closest("label").hidden=pol!==el.dataset.config.startsWith("pol_");
    if (pol) {
      const v=settings.pol_vram==="Auto"?p.gpu:Math.min(+settings.pol_vram,p.gpu||Infinity);
      const stream=Math.min(settings.pol_stream==="Auto"?p.stream:+settings.pol_stream,v?Math.max(1024,v-1536):Infinity);
      const budget=(v?v+" MiB":"Driver managed")+" GPU · "+stream+" MiB streaming";
      $("#polBudget").textContent="Launch limits · "+budget;
      $("#cpuPlan").textContent=p.threads+" available threads · "+(settings.pol_workers==="Auto"?p.workers:settings.pol_workers)+" pipeline workers · "+
        (settings.pol_memory==="Auto"?(p.low?"Conservative":"Standard"):settings.pol_memory)+" memory mode";
      const fsr=settings.pol_scale.startsWith("FSR");
      const output = fsr ? "1920x1080" : settings.pol_output;
      $("#pol_output").value = output;
      $("#scaleHint").textContent = fsr
        ? "FSR 3.1 · 1920 × 1080 output · " + ({"FSR Performance":"50%","FSR Balanced":"58%","FSR Ultra Quality":"77%","FSR Native AA":"100%"}[settings.pol_scale] || "67%") + " render scale"
        : "Title output · " + output;
      $("#polTargetField").hidden = !["Squeezer","Adaptive"].includes(settings.pol_fg);
      $("#polAssistanceField").hidden = settings.pol_fg !== "Squeezer";
      $("#liveTex").disabled = settings.pol_fg === "Squeezer";
      if ($("#liveTex").disabled) $("#liveTex").value = "";
      $("#polFloorField").hidden = !["Adaptive","2x"].includes(polFG());
      $("#polFrameHint").textContent = {
        Off: "Start with real frames. Try Squeezer if you want YAO to adjust texture detail as FPS changes.",
        "2x": "Adds one generated frame between real frames when the rate and motion allow it.",
        Adaptive: "Adds frames when real FPS falls below the target and there are enough real frames for interpolation.",
        Squeezer: "Keeps nearby textures detailed and moves inward only when real FPS stays below the target."
      }[settings.pol_fg];
      $("#polCpuSettings").hidden = !h.zen3;
      $("#polCpuHint").textContent = {
        Auto: "Uses the Zen 3 core count, available threads and memory to choose a worker plan. Leaves more CPU time for frame generation when enabled.",
        Standard: "Sizes standard rendering and streaming workers for this Zen 3 CPU.",
        Direct: "Uses fewer graphics workers and enables the runtime’s CPU optimizations.",
        Hybrid: "Uses more worker concurrency and enables CPU and GPU optimizations.",
        Limited: "Reduces graphics, streaming and automatic pipeline workers to leave more CPU time for other apps."
      }[settings.pol_cpu_mode];
      let label="Custom graphics";
      for (const b of all("[data-look]")) {
        const preset=looks()[b.dataset.look];
        const chosen=Object.entries(preset).every(([k,v])=>settings[k]===v);
        b.setAttribute("aria-pressed",String(chosen));
        if(chosen)label=b.getAttribute("aria-label");
      }
      $("#lookHint").textContent="Current graphics · " + label;
      $("#start").textContent = model.dryRun ? "Test launch" : "Start game";
      if (!session.running) $("#launchTitle").textContent = model.dryRun ? "Review your test setup" : "Ready to play";
      const rows = [["Runtime",model.polName],["Card preset",settings.pol_card === "Auto" ? (model.polDetected || "Auto") : settings.pol_card],["Output",output],
        ["Upscaler",polRenderName(settings.pol_scale)],
        ["Frame mode",settings.pol_fg === "Squeezer" ? "Squeezer · " + polFG() : settings.pol_fg],
        ...(h.zen3 ? [["CPU mode",settings.pol_cpu_mode]] : []),["Base cap",capName(settings.pol_cap)]];
      list("#sideSummary",rows);
      list("#reviewEssentials",[["Graphics",polRenderName(settings.pol_scale) + " · " + output],
        ["Frame mode",settings.pol_fg],["Population",settings.pol_menu ? settings.pol_traffic_density+"% traffic · "+settings.pol_npc_density+"% NPCs" : "Game defaults"]]);
      list("#launchSummary",[["Game folder",settings.game_dir || "Not set"],...rows,["Input",settings.input_mode==="Use runtime setting"?"Automatic":settings.input_mode],["Budgets",budget],["Memory",settings.pol_memory],
        ["Memory guard",settings.pol_guard ? "On":"Off"],["Menu",settings.pol_menu ? "On":"Off"],
        ["Traffic density",densityDescription("traffic_density")],["NPC density",densityDescription("npc_density")]]);
      return;
    }
    const common = [
      ["Runtime",family], ...(settings.graphics_preset ? [["Card preset",settings.graphics_preset]] : []), ["Output",displayName()], ["Hardware profile","Xbox " + settings.profile],
      ["Primary input",settings.input_mode], ["Graphics",renderName()]
    ];
    list("#sideSummary", common);
    const longMemory = settings.long_session_memory && settings.yao_engine === model.choices.yao_engine[1] && settings.early_texture_placement && settings.frame_generation === "off" && settings.profile === "Series S" && settings.resolution === "1080p";
    const plan = cpuPlan();
    showCPUPlan(plan);
    const workers = settings.gpu_choice === "Auto" && settings.preload_threads === "Recommended (8 workers)"
      ? model.sizing.preload : settings.preload_threads.match(/\d+/)?.[0] || settings.preload_threads;
    const review =
      [["Frame cap",hasTarget() ? (settings.adaptive_fps || "—") + " FPS target" : capName(settings.fps)],["Frame generation",frameLabel()],
       ...(settings.frame_generation === "adaptive30" ? [["Object distance", settings.object_detail]] : []),
       ...(squeezing() ? [["Reach FPS at all costs",allCosts() ? "On" : "Off"],["Object distance",allCosts() ? "Automatic (0.25× – 1×)" : "Automatic (1×)"],["Distant textures",allCosts() ? "Lowest allowed" : limits[settings.squeeze_floor]+"%"],["Streaming target",budget()+" MiB"],["Small-object culling",allCosts() ? "Last resort" : "Off"],...(allCosts() ? [["De-escalation factor",(Number(settings.squeeze_factor)/100).toFixed(2)+"×"],["Shadow, reflection and fog quality","Reduced in stages"]] : [])] : []),
       ...(hasLowerScale() && settings.squeeze_lower_scale ? [["Internal render scale", "62.5%"]] : []),
       ["YAO runtime",["adaptive30","squeeze","2x"].includes(settings.frame_generation) ? "YAO Squeezer Raw2" : settings.yao_engine],
       ...(settings.yao_engine === model.choices.yao_engine[1] && ["off","2x"].includes(settings.frame_generation)
         ? [["Early placement",settings.early_texture_placement && settings.frame_generation === "off" ? "On" : "Off"], ["Texture cache",longMemory ? "48 MiB limit" : settings.adaptive_texture_cache ? settings.texture_cache_reserve : "Off"]] : []),
       ...(settings.buffer_lookup ? [["CPU buffer lookup",bufferReason() ? "Paused" : "On"]] : []),["Traffic density",densityDescription("traffic_density")],["NPC density",densityDescription("npc_density")],["Runtime Refresh",!settings.gpu_recovery ? "Off" : canRecover() ? keyName(settings.recovery_key)+(settings.recovery_auto ? " + auto" : "") : "Paused"],
       ["Long-session memory",longMemory ? "On" : settings.long_session_memory ? "Paused" : "Off"],["GPU profiler",!settings.gpu_profiler ? "Off" : settings.frame_generation === "off" ? "On" : "Paused"],["AMD Anti-Lag 2",!settings.amd_antilag ? "Off" : !universal() && settings.frame_generation === "off" ? "On" : "Paused"],["Textures",squeezing() ? "Managed by Squeezer" : settings.texture],["CPU mode",plan.name + (plan.automatic && !settings.lower_cpu ? " (automatic)" : "")],["Pipeline workers",String(workers)],["Motion blur",settings.disable_motion_blur ? "Off" : assist() && settings.fg_blur ? "Stronger if default" : "Game settings"]];
    list("#launchSummary", [["Game folder",settings.game_dir || "Not set"], ...common, ...review]);
    $("#renderHint").textContent = settings.fsr === "off"
      ? displayName() + " · Original renderer without FSR."
      : displayName() + (settings.fsr === "native"
        ? " · FSR smooths rough edges at full resolution." : " · FSR enlarges a smaller picture to fill the screen.");
    featureText($("#fgHint"), settings.fsr === "off"
      ? "Choose an FSR mode to enable frame generation." : squeezing()
      ? (allCosts() ? "Squeezer restores nearby detail first after sustained target FPS and sufficient graphics memory."
        : "After eight seconds of steady real FPS, Squeezer can restore a step. Textures also need spare memory.")
      : hasTarget() ? "Choose a target from 10 to 240 frames per second. YAO can add frames when the game falls behind."
      : settings.frame_generation === "2x"
      ? "Adds one picture between game frames when possible. Fast movement may leave trails. Extra pictures pause after a long stall."
      : "Leave off to measure rendered FPS.");
    $("#kbmPanel").hidden = settings.input_mode === "Controller";
    $("#padPanel").hidden = settings.input_mode === "Keyboard and mouse";
    $("#folderHint").textContent =
      "Select the folder containing game_scarlett_master.exe.";
    $("#useDisplay").hidden = !detected || settings.resolution === detected;
    $("#start").textContent = model.dryRun ? "Test launch" :
      settings.preload_shaders ? "Preload shaders" : "Start game";
    if (!session.running) $("#launchTitle").textContent =
      settings.preload_shaders ? "Prepare shaders" : "Ready to play";
  }

  function rememberPreset() {
    const name = settings.graphics_preset;
    const base = model.presets[name];
    if (!base) return;
    const diff = Object.fromEntries(Object.entries(base)
      .filter(([key, value]) => value !== settings[key]).map(([key]) => [key, settings[key]]));
    if (Object.keys(diff).length) settings.graphics_presets[name] = diff;
    else delete settings.graphics_presets[name];
  }
  function applyPreset(name, reset = false) {
    if (!model.presets[name]) return;
    if (reset) delete settings.graphics_presets[name];
    else rememberPreset();
    Object.assign(settings, model.presets[name], settings.graphics_presets[name] || {});
    settings.graphics_preset = name;
    changed();
    sync();
  }

  function setOptions(select, choices, name = v => v) {
    select.replaceChildren(...choices.map(value => new Option(name(value), value)));
  }

  // A datalist filters its options to the current text, hiding alternatives.
  // Preserve canonical preset names and numeric strings in the saved profile.
  const customField = el => document.getElementById(el.dataset.mib);
  const CUSTOM = "__custom__";

  function checkBudgets() {
    if (settings.polaris) return; // Polaris uses its own validated pol_vram / pol_stream selectors.
    if (hasTarget() && !validCap(settings.adaptive_fps,true))
      throw new Error("Enter a target from 10 to 240 whole FPS.");
    if (!hasTarget() && settings.fps !== "Uncapped" && !validCap(settings.fps,false))
      throw new Error("Enter a whole FPS cap from 1 to 1000 or choose Uncapped.");
    for (const el of all("select[data-mib]")) {
      const input = customField(el);
      if (el.value === CUSTOM && (!/^\d{1,7}$/.test(input.value) || Number(input.value) < 1)) {
        throw new Error(input.getAttribute("aria-label") + " must be a positive whole number.");
      }
    }
  }

  function buildChoices() {
    const {choices} = model;
    const names = {squeeze_assistance:v=>assistanceNames[v], squeeze_factor:v=>(Number(v)/100).toFixed(2)+"×", pol_filter:v=>v==="Default"?"Game setting":v+"×",yao_engine: v => v === choices.yao_engine[1] ? "RX 6600 Optimized" : v, squeeze_floor: v=>({quality:"Full distance · 100%",balanced:"Balanced · 85%",max:"Maximum effort · 70%"})[v], frame_generation: fgName, hair_gpu_memory_budget: v => v[0].toUpperCase()+v.slice(1), resolution: v => dimensions[v], fps: capName, sharpening: v => v === "off" ? "Off" : v};

    names.pol_squeeze_factor = value => (Number(value)/100).toFixed(2)+"×";
    for (const field of ["traffic_density","npc_density","pol_traffic_density","pol_npc_density"])
      names[field]=value=>value==="100" ? "100% · Game default" : value+"%";
    const advanced = all("#advancedGraphics select:not(#textureReserve)");
    $("#profileHint").hidden = advanced.every(el => model.profileKeys.includes(el.dataset.config));
    for (const el of advanced) {
      const key = el.dataset.config;
      names[key] = v => v === "default" ? "Game setting" : key === "grass_lod" ? v + "×" : v[0].toUpperCase() + v.slice(1);
    }
    for (const field of all("select[data-config]")) {
      const key = field.dataset.config;
      const values = key === "graphics_preset" ? Object.keys(model.presets) : choices[key];
      if (key === "graphics_preset") {
        field.replaceChildren();
        if (!settings.graphics_preset) field.add(new Option("Choose your RX 6000 model", ""));
        for (const mobile of [false,true]) {
          const group = element("optgroup");
          group.label = mobile ? "Laptop · RX 6000M and 6000S" : "Desktop · RX 6000";
          for (const name of values) {
            if (model.cardSpecs[name].mobile === mobile)
              group.append(new Option(name + (name === model.detectedCard ? " · detected" : ""),name));
          }
          field.append(group);
        }
        if (field.options[0].value==="") field.options[0].disabled=true;
      } else if (key === "pol_fg") {
        setOptions(field, values, mode => ({Off:"Real frames only","2x":"2× frame generation",Adaptive:"Adaptive frame generation",Squeezer:"Frame Rate Squeezer"})[mode]);
      } else if (key === "pol_scale") {
        setOptions(field, values, polRenderName);
      } else if (key === "pol_card") {
        setOptions(field, values, v => v === "Auto" ? "Auto" : v + (v === model.polDetected ? " · detected" : ""));
      } else if (field.dataset.mib) {
        const amounts = model.budgetValues[key];
        setOptions(field, values, v => amounts[v] ? (v === "Default" ? "" : v + " · ") + amounts[v] + " MiB" : v);
        field.add(new Option("Custom (MiB)", CUSTOM));
        if (!get(key).trim()) field.add(new Option("Runtime default", ""));
      } else setOptions(field, values || [], names[key]);
    }
    for (const mode of ["performance","balanced","quality","native","off","ultra-performance","ultra-quality"]) {
      if (!choices.fsr.includes(mode)) continue;
      const label = element("label", "", "option");
      const radio = element("input");
      radio.type = "radio";
      radio.name = "render";
      radio.value = mode;
      radio.dataset.config = "fsr";
      const span = element("span");
      span.append(element("b", renderer[mode]), element("small",
        ({"off":"No upscaling", native:"Smooth edges at full size", "ultra-quality":"Most detail with upscaling", quality:"Sharper picture", balanced:"Detail and speed", performance:"Faster, softer picture", "ultra-performance":"Most speed, least detail"})[mode]));
      label.append(radio, span);
      $("#renderChoices").append(label);
    }
    for (const [key, label, min, max, step] of [
      ["left_deadzone", "Left dead zone", -95,95,1], ["right_deadzone", "Right dead zone", -95,95,1],
      ["left_sensitivity", "Left sensitivity", .1,4,.05], ["right_sensitivity", "Right sensitivity", .1,4,.05]
    ]) {
      const frame = element("div", "", "field range-row");
      const row = element("div", "", "row");
      const title = element("label", label);
      title.htmlFor = key;
      const output = element("output");
      output.setAttribute("for", key);
      const input = element("input");
      Object.assign(input, {id:key, min, max, step, type:"range"});
      input.dataset.config = key;
      row.append(title, output);
      frame.append(row, input);
      $("#stickGrid").append(frame);
    }
    for (const [id, entries] of [["bindings", model.bindings], ["hotkeys", model.hotkeys], ["polHotkeys", model.polHotkeys]]) {
      for (const [key, [text, defaultKey]] of Object.entries(entries)) {
        const row = element("div", "", "row");
        const button = element("button", "", "btn ghost mini-btn");
        button.type = "button";
        const polHotkey = id === "polHotkeys";
        button.dataset.bind = (id === "bindings" ? "controls." : polHotkey ? "pol_hotkey_" : "hotkey_") + key;
        button.addEventListener("click", () => {
          $("#captureHint").textContent = "Press a key or click in the box to bind a mouse button.";
          $("#captureTarget").textContent = "Waiting for input…";
          binding = {button, defaultKey, polHotkey};
          $("#captureTitle").textContent = text;
          $("#clearKey").hidden = id === "hotkeys";
          $("#capture").showModal();
          $("#captureTarget").focus();
        });
        row.append(element("span", text), button);
        $("#" + id).append(row);
      }
    }
  }

  function defaultMark(value = "") {
    return element("span", " " + (value ? value + " " : "") + "(default)", "default-mark");
  }

  // Decorate displayed text only. Stored preset names and option values stay canonical.
  function markDefaults() {
    const defaults = model.defaults;
    const cpu = defaults.lower_cpu ? "limited" : defaults.direct_graphics ? "direct" : "standard";
    for (const el of [...fields(), $("#cpuMode")]) {
      const key = el.dataset.config;
      const value = key ? readValue(defaults, key) : cpu;
      if(key==="input_mode" && el.value==="Automatic" && value==="Use runtime setting"){
        const mark=defaultMark(); mark.classList.add("polOnly"); el.nextElementSibling.querySelector("b").append(mark);
      }
      if (key==="graphics_preset") continue;
      if (el.tagName === "SELECT") {
        const option = [...el.options].find(o => o.value === value);
        if (option) option.text += " (default)";
      } else if (el.type === "radio" && el.value === value) {
        el.nextElementSibling.querySelector("b").append(defaultMark());
      } else if (el.type === "checkbox") {
        if (key === "fg_blur" || key === "squeeze_all" || key === "squeeze_lower_scale") continue; // State and strength appear below the switch.
        const label = el.previousElementSibling;
        const on = el.hasAttribute("data-invert") ? !value : value;
        (label.querySelector("b") || label.firstChild).after(defaultMark(on ? "On" : "Off"));
      } else if (el.type === "range" || el.type === "number") {
        const unit = key.endsWith("deadzone") ? "%" : key.endsWith("_sensitivity") ? "×" : "";
        el.labels[0].append(defaultMark(value + unit));
      } else if (key === "pipeline_path" || key === "shader_path") {
        el.labels[0].append(defaultMark("Automatic"));
      }
    }
  }

  function keyName(value) {
    const raw = String(value);
    if (["none", "unbound"].includes(raw.toLowerCase())) return "Unbound";
    return /^0x[0-9a-f]{2}$/i.test(raw) ? model.keyNames[parseInt(raw,16)] || raw : raw;
  }

  function sync() {
    for (const el of fields()) {
      const current = get(el.dataset.config);
      if (el.dataset.mib) {
        const input = customField(el);
        const preset = model.choices[el.dataset.config].find(v => v.toLowerCase() === current.trim().toLowerCase());
        el.value = preset || (current.trim() ? CUSTOM : "");
        input.hidden = el.value !== CUSTOM;
        if (!input.hidden) input.value = current.trim();
      } else if (el.type === "radio") el.checked = el.value === current;
      else if (el.type === "checkbox") el.checked = el.hasAttribute("data-invert") ? !current : Boolean(current);
      else {
        if (el.tagName === "SELECT" && current && ![...el.options].some(o => o.value === current)) {
          el.add(new Option(current, current));
        }
        el.value = current ?? "";
      }
      if (el.type === "range") rangeLabel(el);
    }
    for (const el of all("[data-bind]")) {
      const original = keyName(readValue(model.defaults, el.dataset.bind));
      const current = keyName(get(el.dataset.bind));
      const label = el.previousElementSibling;
      label.querySelector(".default-mark")?.remove();
      el.textContent = current;
      if (current === original) el.append(defaultMark());
      else label.append(defaultMark(original));
      el.setAttribute("aria-label", el.previousElementSibling.textContent + " • " + el.textContent);
    }
    summary();
    lock();
  }

  function rangeLabel(el) {
    const label = get(el.dataset.config) + (el.id.endsWith("deadzone") ? "%" : "×");
    el.previousElementSibling.querySelector("output").textContent = label;
    el.setAttribute("aria-valuetext", label);
  }

  function changed() {
    rememberPreset();
    dirty = JSON.stringify(saved) !== JSON.stringify(settings);
    if (cacheDraft()) clearCacheCheck();
    summary();
    lock();
  }

  // Keep edited fields local until a forward step, explicit save or launch.
  async function persist() {
    checkBudgets();
    rememberPreset();
    const result = await api("save", {settings});
    clearCacheCheck();
    settings = result.settings;
    paths = result.paths;
    saved = structuredClone(settings);
    dirty = false;
    sync();
    $("#announce").textContent = "Settings saved.";
  }

  function looks() {
    const card = {...model.polDefaults,...model.polPresets[settings.pol_card]};
    const base = Object.fromEntries(["scale","output","texture","sun","detail","bias","filter","sharp","lighting","cap"].map(key=>["pol_"+key,card["pol_"+key]]));
    const fsr = {...base,pol_output:"1920x1080"};
    return {
      Fast:base,
      FSRFast:{...fsr,pol_scale:"FSR Performance"},
      Everyday:{...fsr,pol_scale:"FSR Balanced"},
      Sharp:{...fsr,pol_scale:"FSR Quality"}
    };
  }
  function bindInputs() {
    $("#cap").oninput = e => {
      if (busy || session.running) return;
      settings[hasTarget() ? "adaptive_fps" : "fps"] = e.target.value;
      changed();
    };
    $("#freeCap").onchange = e => {
      if (busy || session.running || hasTarget()) return;
      settings.fps = e.target.checked ? "Uncapped" : lastCap;
      changed();
    };
    $("#polSqPreview").addEventListener("toggle",updatePolCurve);
    for(const b of all("[data-family]")) b.onclick=()=>{
       settings.gpu_choice=b.dataset.family;
       settings.polaris=settings.gpu_choice==="RX 500" || (settings.gpu_choice==="Auto"&&model.sizing.family==="RX 500");
       changed();sync();
    };
    for(const b of all("[data-look]")) b.onclick=()=>{Object.assign(settings,looks()[b.dataset.look]);changed();sync();};
    $("#resetPolGraphics").onclick=()=>{Object.assign(settings,looks().Fast);changed();sync();};
    function applyPolPreset(choice) {
       settings.pol_card = choice;
       Object.assign(settings,looks().Fast);
       changed();sync();
    }
    $("#resetPol").onclick=()=>applyPolPreset(settings.pol_card);
    $("#cpuMode").onchange = event => {
      settings.lower_cpu = event.target.value === "limited";
      settings.hybrid_graphics = event.target.value === "hybrid";
      settings.direct_graphics = event.target.value === "direct";
      changed();
    };
    for (const el of fields()) {
      if (el.dataset.mib) {
        const input = customField(el);
        const key = el.dataset.config;
        input.oninput = () => {
          if (input.hidden || input.disabled) return;
          val(key, input.value);
          changed();
        };
        el.onchange = () => {
          if (el.disabled) return;
          input.hidden = el.value !== CUSTOM;
          if (input.hidden) val(key, el.value);
          else {
            if (!input.value) input.value = model.budgetValues[key][get(key)] || "";
            val(key, input.value);
            input.focus();
            input.select();
          }
          changed();
        };
        continue;
      }
      const edit = () => {
        if (busy || session.running || el.disabled || (el.type === "radio" && !el.checked)) return;
        const key = el.dataset.config;
        if (key === "graphics_preset") return applyPreset(el.value);
        if (key === "pol_card") return applyPolPreset(el.value);
        if (key === "game_dir") folderEdited();
        const value = el.type === "checkbox"
          ? (el.hasAttribute("data-invert") ? !el.checked : el.checked) : el.value;
        val(key, value);
        if (key === "pol_output") { changed(); sync(); return; }
        if (key === "game_dir") {
          folderTimer = setTimeout(() => checkFolder({passive:true}), 300);
        }
        if (key === "fsr" && value === "off") {
          settings.frame_generation = "off";
          $('[data-config="frame_generation"]').value = "off";
        }
        if (key === "frame_generation" || key === "fsr") {
          if (!hasTarget() && !validCap(settings.adaptive_fps,true)) settings.adaptive_fps = saved.adaptive_fps || "30";
          if (hasTarget() && settings.fps !== "Uncapped" && !validCap(settings.fps,false)) settings.fps = saved.fps || lastCap;
        }
        if (el.type === "range") rangeLabel(el);
        changed();
      };
      el.addEventListener(["radio","checkbox","select-one"].includes(el.type) ? "change" : "input", edit);
    }

    $("#resetAdvanced").onclick = () => {
      for (const el of all("#advancedGraphics select:not(#textureReserve)")) {
        if (!el.disabled) val(el.dataset.config, "default");
      }
      changed();
      sync();
    };
    $("#save").onclick = $("#saveData").onclick = () => transact(persist);
    $("#resetDefaults").onclick = () => $("#confirmDefaults").showModal();
    $("#cancelDefaults").onclick = () => $("#confirmDefaults").close();
    $("#applyDefaults").onclick = () => {
      $("#confirmDefaults").close();
      if (session.running || busy) return;
      const patch = {...model.recommended};
      delete settings.graphics_presets[patch.graphics_preset];
      Object.assign(settings, patch);
      changed();
      sync();
    };
    $("#resetPreset").onclick = () => applyPreset(settings.graphics_preset, true);
    $("#folderJump").onclick = () => {
      $("#folder").scrollIntoView({block:"center"});
      $("#folder").focus({preventScroll:true});
    };
    $("#useDisplay").onclick = () => {
      if (detected) {
        settings.resolution = detected;
        changed();
        sync();
      }
    };
    $("#quickReview").onclick = () => navigate(steps.length - 1);
    $("#setupForm").onsubmit = event => { event.preventDefault(); navigate(1); };
    for (const button of all("[data-go],[data-next]")) {
      button.onclick = () => navigate(Number(button.dataset.go ?? button.dataset.next));
    }
    for (const button of all("[data-pick]")) {
      button.onclick = () => transact(async () => {
        const key = button.dataset.pick;
        const {path} = await api("pick", {key});
        if (!path) return;
        if (key === "game_dir") folderEdited();
        val(key, path);
        changed();
        sync();
        if (key === "game_dir") await checkFolder({navigateOnError:false});
      });
    }
    for (const button of all("[data-default]")) {
      button.onclick = () => {
        val(button.dataset.default, "");
        changed();
        sync();
      };
    }
    for (const button of all("[data-open]")) {
      button.onclick = () => transact(() => api("open", {key: button.dataset.open}), button);
    }
  }

  const virtualKey = key => /^F[0-9]+$/i.test(key) ? Number(key.slice(1)) + 111 : Number(key);
  function setBinding(value) {
    if (binding && value !== undefined && !session.running) {
      if (binding.polHotkey && value !== "none") {
        const conflict = Object.entries(model.polHotkeys).find(([action]) => {
          const key = "pol_hotkey_" + action;
          return key !== binding.button.dataset.bind && virtualKey(settings[key]) === virtualKey(value);
        });
        if (conflict) {
          $("#captureTarget").textContent = "Already used by " + conflict[1][0] + ". Press another key.";
          return;
        }
      }
      if (binding.recovery) {
        const vk = virtualKey;
        const conflict = Object.keys(model.hotkeys).find(k => vk(settings["hotkey_"+k]) === vk(value));
        if (conflict) {
          $("#captureTarget").textContent = "Already used by " + model.hotkeys[conflict][0] + ". Press another key.";
          $("#captureTarget").focus();
          return;
        }
        if (vk(value) >= 112 && vk(value) <= 135) value = "F" + (vk(value) - 111);
      }
      val(binding.button.dataset.bind, value);
      changed();
      sync();
    }
    $("#capture").close();
    binding = null;
  }

  function keyCapture() {
    const target = $("#captureTarget");
    $("#recoveryKey").onclick = () => {
      binding = {button:$("#recoveryKey"), recovery:true, defaultKey:model.defaults.recovery_key};
      $("#captureTitle").textContent = "Refresh key";
      $("#captureHint").textContent = "Press one keyboard key, or click Cancel. Keys used for gameplay will still perform their normal actions.";
      target.textContent = "Listening for a key…";
      $("#clearKey").hidden = true;
      $("#capture").showModal();
      target.focus();
    };
    const setVK = code => setBinding("0x" + code.toString(16).toUpperCase().padStart(2, "0"));
    target.oncontextmenu = ev => ev.preventDefault();
    target.onmousedown = ev => { if (binding && ev.button === 1) ev.preventDefault(); };
    target.onmouseup = ev => {
      ev.preventDefault();
      if (binding?.recovery) return;
      const map = [1,4,2,5,6];
      if (map[ev.button]) setVK(map[ev.button]);
    };
    $("#capture").onkeydown = ev => {
      // Preserve keyboard access to the Cancel, Unbind and Default buttons.
      if ((binding?.recovery || binding?.polHotkey) && ev.target === target) {
        ev.preventDefault();
        if (ev.repeat || ev.isComposing) return;
        const code = ({ShiftLeft:160,ShiftRight:161,ControlLeft:162,ControlRight:163,
                       AltLeft:164,AltRight:165,MetaLeft:91,MetaRight:92})[ev.code] || ev.keyCode;
        if (code >= 7 && code <= 254 && code !== 229) setVK(code);
        else target.textContent = "Key unavailable. Try another key.";
        return;
      }
      if (ev.key === "Tab" || ev.key === "Escape") return;
      if (["Enter"," "].includes(ev.key) && ev.target.tagName === "BUTTON") return;
      ev.preventDefault();
      const code = ev.keyCode;
      if (!ev.repeat && code > 0 && code <= 254 && code !== 3) setVK(code);
    };
    $("#clearKey").onclick = () => setBinding("none");
    $("#resetKey").onclick = () => setBinding(binding.defaultKey);
    $("#cancelKey").onclick = () => setBinding();
    $("#capture").oncancel = () => { binding = null; };
  }

  function dataFiles(data) {
    paths = data.paths;
    if (cacheCheck?.scope && !matchesCacheScope(cacheCheck.scope)) clearCacheCheck();
    $("#saveLocation").textContent = paths.save_dir;
    const count = data.saves.length;
    $("#savesStatus").textContent = count ? count + (count === 1 ? " save file" : " save files") :
      "No saves found in this folder.";
    $("#saveList").hidden = !count;
    $("#saveList").replaceChildren(...data.saves.map(entry => {
      const item = element("li");
      const bytes = Number(entry.size);
      const size = bytes >= 1048576 ? (bytes / 1048576).toFixed(1) + " MiB" :
        bytes >= 1024 ? Math.round(bytes / 1024) + " KiB" : bytes + " B";
      item.append(element("span", entry.name), element("small",
        size + " · " + String(entry.modified).replace("T", " ").slice(0,16)));
      return item;
    }));
    summary();
  }

  function returnToPage() {
    showPage(page);
    window.scrollTo(0, previousScroll);

  }

  function bindData() {
    $("#dataButton").onclick = () => {
      if (onData) return returnToPage();
      previousScroll = window.scrollY;
      showPage("myData");
      loadCacheData();
    };
    $("#returnFromData").onclick = returnToPage;
    $("#refreshSaves").onclick = () => transact(async () => dataFiles(await api("data")));
    $("#refreshCache").onclick = loadCacheData;
    $("#editInstall").onclick = () => { showPage(0); $("#folder").focus(); };
    $("#detect").onclick = () => transact(async () => {
       const hw=await api("hardware");
       const priorVram=model.hardware.vramMB;
       model.hardware=hw;
       model.recommended=hw.recommended;
       model.detectedCard=hw.detectedCard;
       for(const opt of $("#preset").options) {
         if(opt.value) opt.text=opt.value+(opt.value===hw.detectedCard?" · detected":"");
       }
       if(!session.running && !settings.graphics_preset && hw.detectedCard && !settings.polaris) {
         settings.graphics_preset=hw.detectedCard;
       }
       model.rx6600=hw.rx6600;
       model.sizing=hw.sizing;
       const oldPolCard=model.polDetected;
       model.polDefaults=hw.polDefaults;
       model.polPresets=hw.polPresets;
       model.polDetected=hw.polDetected;
       for (const opt of $("#polCard").options) {
         if(opt.value!=="Auto") opt.text=opt.value+(opt.value===hw.polDetected?" · detected":"");
       }
       if(settings.gpu_choice==="Auto" && !session.running)settings.polaris=hw.sizing.family==="RX 500";
       if(!session.running && settings.polaris && settings.pol_card==="Auto" && (oldPolCard!==hw.polDetected || priorVram!==hw.vramMB))
         Object.assign(settings,hw.polPresets.Auto);
       for(const key of ["pol_sun","pol_scale"]) {
         model.defaults[key]=hw.polDefaults[key];
         const input=$('[data-config="'+key+'"]');
         if(key==="pol_scale")for(const opt of input.options)opt.text=opt.text.replace(" (default)","")+(opt.value===model.defaults[key]?" (default)":"");
         else input.closest("label").querySelector(".default-mark").textContent=(model.defaults[key]?" On":" Off")+" (default)";
       }
       hardware(hw);changed();sync();
    });
  }

  let launchLogRequest = 0;
  function updateLaunchLog(info) {
    ++launchLogRequest;
    const reported = typeof info?.path === "string" && info.path;
    const folder = reported || (typeof paths?.logs === "string" ? paths.logs : "");
    const state = reported ? info.state : "unknown";
    const root = $("#launchLogRoot"), hint = $("#launchLogState");
    const location = folder || "Not reported yet.";
    let note = "Log folder status unavailable.";
    switch (state) {
      case "present": note = "The folder exists. A session log may not have been written yet."; break;
      case "not_created": note = "This folder hasn’t been created yet. The launcher normally creates it after the runtime process starts. If launch stops earlier, use the output below."; break;
      case "not_directory": note = "The log path exists but is not a folder."; break;
      case "linked": note = "This is a linked folder. The launcher hasn’t checked its destination."; break;
      case "unavailable": note = "The launcher couldn’t verify the log folder."; break;
    }
    if (root.textContent !== location) root.textContent = location;
    if (hint.textContent !== note) hint.textContent = note;
    $("#openLaunchLog").hidden = !folder || ["not_created","not_directory","linked","unavailable"].includes(state);
  }

  let lastStartupRows = "";
  function updateStartupTiming(info) {
    const panel = $("#startupTiming");
    const events = info?.events;
    panel.hidden = !events;
    if (!events) return;
    const warmLabels = {isolated:"isolated preparation",waiting:"waiting",
      background:"background preparation",done:"done reported"};
    const preflight = events.preflight_ended?.detail;
    const launchName = info.launchKind === "wrapper" ? "Launch wrapper" : "Runtime process";
    const warm = events.pipeline_prep_observed?.detail;
    const entries = [
      ["Launcher start",events.preflight_started],
      [preflight === "failed" ? "Launcher preflight failed" : "Launcher preflight finished",events.preflight_ended],
      [events.launch_process_failed ? launchName + " failed to start" : launchName + " started",
        events.launch_process_failed || events.launch_process_started],
      ["Runtime process identified",events.runtime_process_identified],
      ["Title image mapping reported",events.title_mapping_reported],
      ["Pipeline prep status observed" + (warmLabels[warm] ? ": " + warmLabels[warm] : ""),
        events.pipeline_prep_observed]
    ];
    const rows = entries.map(([name,event]) => [name,
      Number.isSafeInteger(event?.ms) && event.ms >= 0 ? (event.ms/1000).toFixed(3) + " s" :
        info.dryRun ? "Not run (dry check)" : "Not observed"]);
    const key = JSON.stringify(rows);
    if (lastStartupRows === key) return;
    lastStartupRows = key;
    list("#startupTimingRows",rows);
  }

  function bindLaunchLog() {
    const detail = $("#launchLogDetails");
    detail.addEventListener("toggle", async () => {
      const request = ++launchLogRequest;
      if (!detail.open) return;
      try {
        const status = await api("status");
        if (detail.open && request === launchLogRequest) {
          updateLaunchLog(status.launchLog);
          updateStartupTiming(status.startupTiming);
        }
      } catch {
        // Keep the last reported state if the local status request cannot complete.
      }
    });
  }

  function updateSession(status) {
    const switched = session.running !== status.running || session.gameReady !== status.gameReady;
    session = status;
    if (!status.running && $("#confirmStop").open) $("#confirmStop").close();

    const elapsed = Math.max(0, Math.floor(Number(status.elapsed) || 0));
    $("#sessionTime").textContent = [Math.floor(elapsed / 3600), Math.floor(elapsed / 60) % 60, elapsed % 60]
      .map(n => String(n).padStart(2,"0")).join(":");
    $(".timerbox").classList.toggle("idle",!status.running && !elapsed);
    $("#timerLabel").textContent = status.running ? (status.gameReady ? "Current session" : "Starting session") : elapsed ? "Last session" : "Session time";
    const message = status.running ? (
      !settings.polaris && settings.preload_shaders ? "Building the shader cache…" : "Game session running.") :
      model.dryRun && status.args ? "Launch arguments checked. No game was started." :
      status.exit_code != null ? status.exit_code === 0 ? "Session ended." :
        "Session ended with exit code " + status.exit_code + ". Check the launch log." : "No session running.";
    const prep=status.pipelinePrep;
    const preparing = !!(settings.polaris && status.running && prep?.state === "preplay");
    const dawn = $("#dawnLoading");
    if (preparing) {
      if (!dawn.open) dawn.showModal();
      $("#dawnLoadStage").textContent = prep.label;
      const bar = $("#dawnLoadProgress");
      bar.max = Math.max(prep.total,1);
      if (prep.total) bar.value = prep.made; else bar.removeAttribute("value");
      $("#dawnLoadCount").textContent = prep.total ? prep.made.toLocaleString()+" / "+prep.total.toLocaleString() : "";
      $("#dawnLoadShaders").textContent = Number.isFinite(prep.cached) ?
        prep.cached.toLocaleString()+" compatible shaders ready" : prep.label.includes("shader") ? "Loading from cache or compiling" : "Checking compatible records";
      $("#dawnLoadPipelines").textContent = Number.isFinite(prep.cached) ?
        prep.made.toLocaleString()+" / "+prep.total.toLocaleString()+" ready" : "Waiting for verified shader inputs";
      $("#dawnCancel").disabled = prep.label.startsWith("Cancelling");
    } else if (dawn.open) dawn.close();
    const waiting=prep?.state==="waiting" && !prep.capped;
    $("#prepPanel").hidden=!(status.running && settings.polaris && prep && (prep.capped || prep.state!=="idle"));
    if(!$("#prepPanel").hidden){
      $("#prepLabel").textContent=prep.state==="preplay"?prep.label:prep.state==="isolated"?"Preparing shaders in separate processes":prep.capped?"Cache or memory limit reached":waiting?"Preparing pipelines during loading":
        prep.state==="background"?"Preparing pipelines in the background":"Loading queue finished";
        const parts=prep.state==="preplay" && Number.isFinite(prep.shaders);
        $("#shaderRow").hidden=!parts;
        if(parts){
          $("#shaderLabel").textContent="Shaders · "+prep.cached.toLocaleString()+" cached / "+prep.shaders.toLocaleString()+" found"+(prep.unsupported?" · "+prep.unsupported+" unsupported":"");
          $("#shaderBar").max=Math.max(1,prep.shaders);
          $("#shaderBar").value=prep.cached+prep.unsupported;
        }
      const bar=$("#prepBar");
      bar.hidden=prep.capped;
      bar.max=Math.max(1,prep.total);
      if(prep.total)bar.value=prep.made; else bar.removeAttribute("value");
      $("#prepHint").textContent=prep.state==="preplay"?(prep.total?
          prep.made.toLocaleString()+" / "+prep.total.toLocaleString()+" checked · Game starts after preparation":"Waiting for the local compiler…"):prep.state==="isolated"?"Checking recorded pipelines. Completed work is saved.":prep.capped?"Warmup stopped to leave room for the game.":(
         prep.made.toLocaleString()+" / "+prep.total.toLocaleString()+" prepared · "+prep.pending.toLocaleString()+" pending"+
         (waiting?" · The queue can grow as the game loads. The startup queue is still active.":""));
    }
    $("#sessionStatus").textContent = status.error || (prep?.state==="preplay"?"Preparing graphics before launch…":waiting?"Preparing graphics on the loading screen…":message);
    updateLaunchLog(status.launchLog);
    if ($("#launchLogDetails").open) updateStartupTiming(status.startupTiming);
    const log = $("#log");
    const text = (status.lines || []).join("\n") || (status.args || []).join(" ") || "No launch output yet.";
    if (log.textContent !== text) {
      const nearEnd = log.scrollHeight - log.scrollTop - log.clientHeight < 30;
      log.textContent = text;
      if (nearEnd) log.scrollTop = log.scrollHeight;
    }
    $("#polLive").hidden = !(status.gameReady && settings.polaris);
    if (!status.running) {
      for (const field of all("#polLive select")) field.value="";
      $("#liveResult").textContent="";
    }
    if (status.running) $("#launchTitle").textContent = !settings.polaris && settings.preload_shaders ? "Preparing shaders" :
      waiting ? "Preparing graphics" : status.gameReady ? "Game in progress" : "Starting game";
    else summary();
    const refresh = $("#refreshRuntime");
    refresh.textContent = status.refreshCooldown > 0 ? "Refresh in " + status.refreshCooldown + "s" : "Runtime Refresh";
    refresh.hidden = !status.running || !status.canRefresh;
    refresh.disabled = busy || !status.canRefresh || status.refreshCooldown > 0;
    if (status.canRefresh && status.refreshCooldown > 26)
      $("#sessionStatus").textContent = "Refresh requested. Check the in-game notice for results.";
    if (switched) lock();
    schedulePoll();
  }

  function schedulePoll(delay = 1000) {
    clearTimeout(poll);
    if (!session.running || document.hidden) return;
    poll = setTimeout(async () => {
      if (busy) return schedulePoll();
      const request = ++activeRequest;
      try {
        const status = await api("status");
        if (request === activeRequest) updateSession(status);
      } catch (err) {
        if (request === activeRequest) {
          $("#sessionStatus").textContent = "Waiting for the launcher to reconnect…";
          schedulePoll();
        }
      }
    }, delay);
  }

  function bindSession() {
    bindLaunchLog();
    document.addEventListener("visibilitychange", () => schedulePoll(0));
    $("#applyLive").onclick = () => transact(async () => {
      $("#liveResult").textContent="";
      await api("pol_live",{fg:$("#liveFg").value,texmax:$("#liveTex").value,ambient:$("#liveLight").value});
      $("#liveResult").textContent=" Sent to runtime";
    });
    $("#start").onclick = () => transact(async () => {
      if (session.running || !await checkFolder()) return;
      checkBudgets();
      rememberPreset();
      const status = await api("launch", {settings});
      if (!model.dryRun) {
        saved = structuredClone(settings);
        dirty = false;
      }
      updateSession(status);
      if (!model.dryRun) dataFiles(await api("data"));
    });
    $("#refreshRuntime").onclick = () => transact(async () => {
      ++activeRequest;
      updateSession(await api("refresh"));
    });
    $("#stop").onclick = () => session.pipelinePrep?.state==="preplay"
      ? transact(async()=>updateSession(await api("stop"))) : $("#confirmStop").showModal();
    $("#cancelStop").onclick = () => $("#confirmStop").close();
    $("#endSession").onclick = () => {
      $("#confirmStop").close();
      if (!session.running) return;
      transact(async () => {
        ++activeRequest;
        try {
          updateSession(await api("stop"));
          if (session.running) $("#sessionStatus").textContent = "Waiting for the game to close…";
        } finally {
          schedulePoll();
        }
      });
    };
  }

  function bindUpdates() {
    const dialog = $("#updateDialog");
    const toggle = $("#autoUpdate");
    const check = $("#checkUpdate");
    const status = $("#updateStatus");
    let timer;
    async function refresh(method = "update_info") {
      clearTimeout(timer);
      try {
        const data = await api(method, {enabled:toggle.checked});
        status.textContent = "YAO " + data.version + " · " + data.status;
        $("#launcherVersion").textContent = "v" + data.version;
        toggle.checked = data.enabled;
        toggle.disabled = true;
        check.disabled = data.busy || !data.enabled;
        $("#updates").textContent = data.ready ? "Update ready" : "Updates";
        if (data.busy) timer = setTimeout(() => refresh(), 1500);
      } catch (error) {
        status.textContent = error.message;
      }
    }
    $("#updates").onclick = () => { dialog.showModal(); refresh(); };
    $("#closeUpdates").onclick = () => dialog.close();
    toggle.onchange = () => refresh("update_toggle");
    check.onclick = () => refresh("update_check");
    refresh();
  }

  function bindMods(){
    const modal=$("#modDialog"), list=$("#modList"), error=$("#modError");
    let pending=false;
    async function run(method,params){
      if(pending || session.running)return;
      pending=true;error.textContent="";
      try{model.mods=await api(method,params);render();}
      catch(e){error.textContent=e.message;render();}
      finally{pending=false;}
    }
    function render(){
      const active=model.mods.filter(m=>m.enabled);
      $("#modsBtn").textContent=active.length?"Mods · "+active.length:"Mods";
      $("#modsBtn").classList.toggle("selected",!!active.length);
      $("#modCount").textContent=active.length+" enabled / "+model.mods.length+" installed";
      $("#activeMods").hidden=!active.length;
      $("#activeMods").textContent="Enabled mods · "+active.map(m=>m.title).join(", ");
      list.replaceChildren();
      if(!model.mods.length)list.append(element("p","No mods installed yet.","machine"));
      for(const m of model.mods){
        const card=element("div","","modRow"),top=element("div","","row");
        top.append(element("h3",m.title),element("b",m.enabled?"Enabled":"Disabled",m.enabled?"activeMod":"hint"));
        card.append(top,element("p",m.files.map(f=>f.name).join(", "),"hint"));
        const row=element("div","","row");
        if(m.players){
          card.append(element("p","@vyksav · F8 opens co-op. Plugin mode only. Dynamic camera and exclusive player-one controller routing require the separate co-op runtime. YAO compatibility is untested.","hint"));
          const players=element("select");players.setAttribute("aria-label","Players");
          for(const n of [2,3,4])players.add(new Option(n+" players",String(n),false,n===m.players));
          players.onchange=()=>run("mods_change",{op:"players",id:m.id,players:Number(players.value)});
          row.append(players);
        }
        const toggle=element("button",m.enabled?"Disable":"Enable","btn "+(m.enabled?"ghost":"primary"));
        toggle.onclick=()=>{
          if(!m.enabled&&!window.confirm("Run native code from "+m.title+" on future game launches? Only enable mods you trust."))return;
          run("mods_change",{op:m.enabled?"disable":"enable",id:m.id});
        };
        const remove=element("button","Remove","btn ghost");
        remove.onclick=()=>{if(window.confirm("Remove "+m.title+" from YAO? The original file stays in place."))run("mods_change",{op:"remove",id:m.id});};
        row.append(toggle,remove);card.append(row);list.append(card);
        window.YaoHelp.mod(row);
      }
    }
    $("#modsBtn").onclick=()=>{error.textContent="";modal.showModal();};
    $("#closeMods").onclick=()=>modal.close();
    $("#importMod").onclick=()=>run("mods_import",{});
    render();
  }

  async function initialize() {
    if (typeof window.yao !== "function") throw new Error("Reopen YAO Launcher to connect to Windows.");
    model = await api("init");
    settings = model.settings;
    session = model.session;
    paths = model.paths;
    saved = structuredClone(settings);
    reached = await checkFolder({passive:true}) ? steps.length - 1 : 0;
    buildChoices();
    markDefaults();
    hardware(model.hardware);
    dataFiles(model);
    bindInputs();
    bindData();
    bindSession();
    $("#dawnCancel").onclick = () => transact(async () => updateSession(await api("stop")));
    $("#dawnLoading").addEventListener("cancel", event => { event.preventDefault(); $("#dawnCancel").click(); });
    bindUpdates();
    bindMods();
    $("#hairHint").hidden = model.hasHairSetting;
    keyCapture();
    sync();
    showPage(session.running ? steps.length - 1 : 0, false);
    updateSession(session);
    $(".workspace").inert = false;
    const notice = $("#compatibilityNotice");
    $("#closeCompatibility").onclick = () => {
      notice.open = false;
      notice.querySelector("summary").focus({preventScroll:true});
      notice.scrollIntoView({block:"nearest"});
    };
    if (model.showCompatibility && !session.running) {
      notice.open = true;
      // Only record a visit when a visible Setup page has rendered.
      requestAnimationFrame(() => requestAnimationFrame(() => {
        api("compatibility_shown").catch(() => {});
      }));
    }
    window.YaoHelp.install(featureText);

    document.body.dataset.ready = "true";
    window.addEventListener("beforeunload", event => {
      if (dirty) {
        event.preventDefault();
        event.returnValue = "";
      }
    });
  }
  $("#dismiss").onclick = dismiss;
  $("#sqChoice").append(shortcut());
  initialize().catch(error => {
    $("#statusBadge").textContent = "Unavailable";
    $("#saveNote").textContent = "Launcher initialization failed.";
    $("#dismiss").textContent = "Retry";
    $("#dismiss").onclick = () => location.reload();
    sendError(error);
  });
})();


function fgName(mode) {
  return {off:"Off","2x":"2× FSR",adaptive30:"Adaptive FG",squeeze:"Frame Rate Squeezer"}[mode] || "Off";
}


