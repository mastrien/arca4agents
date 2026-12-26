import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/material.dart';

import 'attention.dart';
import 'home_widget.dart';
import 'models.dart';
import 'src/rust/api/arca.dart' as arca;
import 'store/date_actions.dart';
import 'store/decision_actions.dart';
import 'store/project_actions.dart';
import 'store/settings_actions.dart';
import 'store/stats_reads.dart';
import 'store/store_core.dart';
import 'store/task_actions.dart';
import 'theme.dart';

/// Estado do app: board atual, filtros e sincronização. Toda escrita passa pelo núcleo em Rust.
class ArcaStore extends StoreCore
    with WidgetsBindingObserver, TaskActions, DecisionActions, ProjectActions, DateActions, SettingsActions, StatsReads {
  final HomeWidgetBridge widgetBridge;

  final AttentionBridge attention;

  ArcaStore({HomeWidgetBridge? widgetBridge, this.attention = const AttentionBridge()})
      : widgetBridge = widgetBridge ?? HomeWidgetBridge();

  Board? board;
  DatesOverview? dates;
  String? project;
  String authors = 'all';

  List<Peer> peers = [];
  bool syncing = false;
  String? lastSyncMessage;
  /// Resultado da última tentativa: `null` antes da primeira.
  bool? lastSyncOk;
  bool hasUnreadChangelog = false;
  ThemeMode themeMode = ThemeMode.system;

  /// Avisar pelo sistema quando um agente espera o usuário. Só no Android.
  bool notifyAttention = false;
  /// Por que a opção acima não ficou ligada.
  String? attentionProblem;
  bool get canNotify => Platform.isAndroid;

  static const _notPermitted =
      'O Android não deixou o Arca notificar. Libere as notificações do Arca nas configurações do sistema e ligue de novo.';

  Timer? _timer;

  /// Com o app aberto, tenta sincronizar a cada minuto (só funciona na rede de casa).
  static const syncEvery = Duration(minutes: 1);

  Future<void> start() async {
    WidgetsBinding.instance.addObserver(this);
    await reload();
    await loadPeers();
    await _refreshChangelogBadge();
    await _loadThemeMode();
    await loadAttention();
    unawaited(sync(quiet: true));
    _timer = Timer.periodic(syncEvery, (_) => sync(quiet: true));
  }

  Future<void> _loadThemeMode() async {
    try {
      themeMode = parseThemeMode(await arca.themeMode());
      notifyListeners();
    } catch (_) {}
  }

  Future<void> setThemeMode(ThemeMode mode) async {
    if (themeMode == mode) return;
    final previous = themeMode;
    themeMode = mode;
    notifyListeners();
    try {
      themeMode = parseThemeMode(await arca.setThemeMode(mode: themeModeToWire(mode)));
      error = null;
      notifyListeners();
    } catch (e) {
      themeMode = previous;
      error = '$e';
      notifyListeners();
    }
  }

  Future<void> loadAttention() async {
    try {
      notifyAttention = await arca.attentionEnabled();
      await _checkAttentionPermission();
      await _scheduleAttention();
      notifyListeners();
    } catch (_) {}
  }

  Future<void> setNotifyAttention(bool on) async {
    attentionProblem = null;
    if (on && !await attention.requestPermission()) {
      attentionProblem = _notPermitted;
      notifyListeners();
      return;
    }
    if (await run(() => arca.setAttentionEnabled(enabled: on))) {
      notifyAttention = on;
      await _scheduleAttention();
      notifyListeners();
    }
  }

  /// A permissão pode ser retirada nas configurações do sistema com a opção ligada.
  Future<void> _checkAttentionPermission() async {
    if (!notifyAttention || await attention.permitted()) return;
    await arca.setAttentionEnabled(enabled: false);
    notifyAttention = false;
    attentionProblem = _notPermitted;
  }

  Future<void> _scheduleAttention() => attention.schedule(notifyAttention && peers.isNotEmpty);

  Future<void> _refreshChangelogBadge() async {
    try {
      final view = await changelog();
      hasUnreadChangelog = view.hasUnread;
      notifyListeners();
    } catch (_) {}
  }

  @override
  void dispose() {
    _timer?.cancel();
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    // Ao voltar para o app (ex.: chegou em casa), sincroniza e relê o board.
    if (state == AppLifecycleState.resumed) {
      unawaited(sync(quiet: true));
      if (notifyAttention) unawaited(loadAttention());
    }
  }

  /// O app está na tela. Fechado, mas ainda na memória, ele segue sincronizando e precisa avisar.
  bool get _visible => switch (WidgetsBinding.instance.lifecycleState) {
        AppLifecycleState.hidden || AppLifecycleState.paused || AppLifecycleState.detached => false,
        _ => true,
      };

  @override
  Future<void> reload() async {
    try {
      final results = await Future.wait([
        arca.board(project: project, authors: authors),
        arca.datesOverview(),
      ]);
      board = Board.fromJson(jsonDecode(results[0]));
      dates = DatesOverview.fromJson(jsonDecode(results[1]));
      error = null;
      unawaited(_syncHomeWidgets());
    } catch (e) {
      error = '$e';
    }
    notifyListeners();
  }

  Future<void> _syncHomeWidgets() async {
    try {
      final snapshotBoard = (project == null && authors == 'all') ? board! : await boardAll();
      await widgetBridge.syncFromBoard(snapshotBoard);
    } catch (_) {
      // Widget nunca pode interromper o fluxo principal do app.
    }
  }

  void setProject(String? value) {
    project = value;
    reload();
  }

  void setAuthors(String value) {
    authors = value;
    reload();
  }

  Future<ChangelogView> changelog() async => ChangelogView.fromJson(jsonDecode(await arca.changelog()));

  Future<void> markChangelogSeen([String? version]) async {
    await arca.markChangelogSeen(version: version);
    if (hasUnreadChangelog) {
      hasUnreadChangelog = false;
      notifyListeners();
    }
  }

  /// Board sem filtro de projeto nem de autor, para os gráficos.
  Future<Board> boardAll() async => Board.fromJson(jsonDecode(await arca.board(project: null, authors: 'all')));

  // ---------- Sincronização ----------

  Future<void> loadPeers() async {
    try {
      peers = (jsonDecode(await arca.peers()) as List).map((e) => Peer.fromJson(e)).toList();
    } catch (e) {
      error = '$e';
    }
    notifyListeners();
  }

  /// Pareia com o PC a partir do conteúdo do QR code e já sincroniza.
  Future<bool> pair(String code) async {
    try {
      await arca.pair(code: code);
      await loadPeers();
      await _scheduleAttention();
      await sync();
      return true;
    } catch (e) {
      error = '$e';
      notifyListeners();
      return false;
    }
  }

  Future<void> unpair(String device) async {
    await run(() => arca.unpair(device: device));
    await loadPeers();
    await _scheduleAttention();
  }

  /// `quiet`: falhas (ex.: fora de casa) não viram mensagem de erro, só ficam em `lastSyncMessage`.
  Future<void> sync({bool quiet = false}) async {
    if (syncing || peers.isEmpty) return;
    syncing = true;
    notifyListeners();
    String? failure;
    try {
      final results = jsonDecode(await arca.syncNow()) as List;
      final failed = results.where((r) => r['ok'] != true).toList();
      final now = DateTime.now();
      final time = '${now.hour.toString().padLeft(2, '0')}:${now.minute.toString().padLeft(2, '0')}';
      lastSyncOk = failed.isEmpty;
      if (failed.isEmpty) {
        lastSyncMessage = 'Sincronizado às $time';
      } else {
        lastSyncMessage = 'Sem conexão com o PC ($time)';
        failure = failed.map((r) => '${r['peer']}: ${r['error']}').join('\n');
      }
      await attention.afterSync(results, visible: _visible);
    } catch (e) {
      lastSyncOk = false;
      failure = '$e';
    } finally {
      syncing = false;
      await loadPeers();
      await reload();
      // Só depois de reler o quadro, que limpa o erro anterior.
      if (!quiet && failure != null) reportError(failure);
    }
  }

  void reportError(String message) {
    error = message;
    notifyListeners();
  }

  void clearError() {
    error = null;
    notifyListeners();
  }
}
