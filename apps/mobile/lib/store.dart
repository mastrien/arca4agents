import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/material.dart';

import 'attention.dart';
import 'home_widget.dart';
import 'models.dart';
import 'src/rust/api/arca.dart' as arca;
import 'theme.dart';

/// Estado do app: board atual, filtros e sincronização. Toda escrita passa pelo núcleo em Rust.
class ArcaStore extends ChangeNotifier with WidgetsBindingObserver {
  final HomeWidgetBridge widgetBridge;

  final AttentionBridge attention;

  ArcaStore({HomeWidgetBridge? widgetBridge, this.attention = const AttentionBridge()})
      : widgetBridge = widgetBridge ?? HomeWidgetBridge();

  Board? board;
  DatesOverview? dates;
  String? project;
  String authors = 'all';
  String? error;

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

  /// Executa uma ação, mostra o erro (se houver) e relê o board.
  Future<bool> run(Future<void> Function() action) async {
    try {
      await action();
      error = null;
      await reload();
      return true;
    } catch (e) {
      error = '$e';
      notifyListeners();
      return false;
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

  /// Id da tarefa criada, ou nulo se falhou (o erro fica em [error]).
  Future<int?> addTask({
    required String title,
    String? due,
    String? project,
    bool daily = false,
    String status = 'CART',
    int? repeatEveryDays,
    String? repeatAnchor,
    String? notes,
  }) async {
    int? id;
    await run(() async {
      id = (await arca.addTask(
        input: jsonEncode({
          'title': title,
          'due': due,
          'project': project,
          'daily': daily,
          'status': status,
          'repeat_every_days': ?repeatEveryDays,
          if (repeatAnchor != null && repeatAnchor.isNotEmpty) 'repeat_anchor': repeatAnchor,
          'notes': ?notes,
        }),
      ))
          .toInt();
    });
    return id;
  }

  /// Aviso a mostrar depois que a tarefa [id] entrou no carrinho; nulo se está dentro do limite.
  Future<CartOverflow?> cartOverflow(int id) async {
    try {
      final json = jsonDecode(await arca.cartOverflow(id: id));
      return json == null ? null : CartOverflow.fromJson(json);
    } catch (_) {
      return null; // é só um aviso: a tarefa já entrou no carrinho
    }
  }

  Future<bool> editTask(
    int id, {
    String? title,
    String? due,
    String? project,
    bool? daily,
    int? repeatEveryDays,
    String? repeatAnchor,
    String? notes,
    List<int> addBlockers = const [],
    List<int> removeBlockers = const [],
  }) =>
      run(() => arca.editTask(
            id: id,
            changes: jsonEncode({
              'title': title,
              'due': due ?? '',
              'project': project ?? '',
              'daily': daily,
              'repeat_every_days': ?repeatEveryDays,
              if (repeatAnchor != null && repeatAnchor.isNotEmpty) 'repeat_anchor': repeatAnchor,
              'notes': ?notes,
              'add_blockers': addBlockers,
              'remove_blockers': removeBlockers,
            }),
          ));

  /// Tarefas que podem bloquear `id`.
  Future<List<Blocker>> blockerOptions(int id) async =>
      [for (final b in jsonDecode(await arca.blockerOptions(id: id)) as List) Blocker.fromJson(b)];

  Future<bool> moveTask(int id, String status) => run(() => arca.moveTask(id: id, status: status));
  /// Desfaz um [moveTask]: a tarefa volta com a data de entrada no carrinho que tinha antes.
  Future<bool> restoreTask(TaskView before) =>
      run(() => arca.restoreTask(id: before.id, status: before.status, cartedAt: before.cartedAt));
  Future<bool> keepTask(int id) => run(() => arca.keepTask(id: id));
  Future<bool> setReviewWeeks(int weeks) => run(() => arca.setReviewWeeks(weeks: weeks));
  Future<bool> keepOnShelf(int id) => run(() => arca.keepOnShelf(id: id));
  /// Começa a revisão da estante, ou nulo se falhou (o erro fica em [error]).
  Future<List<ReviewItem>?> startReview() async {
    List<ReviewItem>? items;
    await run(() async => items = (jsonDecode(await arca.startReview()) as List).map((e) => ReviewItem.fromJson(e)).toList());
    return items;
  }

  Future<bool> deleteTask(int id) => run(() => arca.deleteTask(id: id));
  Future<bool> approve(int id) => run(() => arca.approveSuggestion(id: id));
  /// [reason]: motivo opcional, que o agente lê em `list_suggestions`.
  Future<bool> reject(int id, {String? reason}) {
    final r = reason?.trim();
    return run(() => arca.rejectSuggestion(id: id, reason: r == null || r.isEmpty ? null : r));
  }

  Future<List<DecisionSummaryView>> listDecisions({String? project, bool includeAll = false}) async {
    final raw = await arca.decisions(project: project, includeAll: includeAll);
    return (jsonDecode(raw) as List).map((e) => DecisionSummaryView.fromJson(e as Map<String, dynamic>)).toList();
  }

  Future<DecisionView> getDecision(int id) async {
    final raw = await arca.decision(id: id);
    return DecisionView.fromJson(jsonDecode(raw) as Map<String, dynamic>);
  }

  Future<DecisionView> resolveDecision(
    int id, {
    List<String> selectedOptions = const [],
    bool? approved,
    String? notes,
  }) async {
    final raw = await arca.resolveDecision(
      id: id,
      input: jsonEncode({
        'selected_options': selectedOptions,
        'approved': ?approved,
        'notes': ?notes,
      }),
    );
    final updated = DecisionView.fromJson(jsonDecode(raw) as Map<String, dynamic>);
    await reload();
    return updated;
  }

  Future<DecisionView> reopenDecision(int id) async {
    final raw = await arca.reopenDecision(id: id);
    final updated = DecisionView.fromJson(jsonDecode(raw) as Map<String, dynamic>);
    await reload();
    return updated;
  }

  Future<bool> deleteDecision(int id) => run(() => arca.deleteDecision(id: id));

  Future<bool> addProject(String name, String policy, {bool? isPrivate}) =>
      run(() => arca.addProject(name: name, policy: policy, private: isPrivate));
  Future<bool> setPolicy(int id, String policy) => run(() => arca.editProject(id: id, changes: jsonEncode({'policy': policy})));
  Future<bool> setMuted(int id, bool muted) => run(() => arca.editProject(id: id, changes: jsonEncode({'muted': muted})));
  Future<bool> setPrivate(int id, bool isPrivate) => run(() => arca.editProject(id: id, changes: jsonEncode({'private': isPrivate})));
  Future<bool> setPrivateDefault(bool enabled) => run(() => arca.setPrivateDefault(enabled: enabled));
  Future<bool> setCartLimit(int? limit) => run(() => arca.setCartLimit(limit: limit));
  Future<bool> setCartLifetime(int? days) => run(() => arca.setCartLifetime(days: days));

  /// Ao ligar, devolve o aviso de quantas tarefas já passaram do prazo.
  Future<String?> setCartAutoReturn(bool enabled) async {
    String? notice;
    await run(() async => notice = await arca.setCartAutoReturn(enabled: enabled));
    return notice;
  }

  Future<bool> setTaskSort(String sort) => run(() => arca.setTaskSort(sort: sort));
  Future<bool> deleteProject(int id) => run(() => arca.deleteProject(id: id));

  Future<bool> addBirthday({
    required String name,
    String? group,
    required int month,
    required int day,
    int? year,
    String? note,
  }) =>
      run(
        () => arca.addBirthday(
          input: jsonEncode({
            'name': name,
            'group': ?group,
            'month': month,
            'day': day,
            'year': ?year,
            'note': ?note,
          }),
        ),
      );

  Future<bool> editBirthday(
    int id, {
    String? name,
    String? group,
    int? month,
    int? day,
    int? year,
    String? note,
  }) =>
      run(
        () => arca.editBirthday(
          id: id,
          changes: jsonEncode({
            'name': ?name,
            'group': ?group,
            'month': ?month,
            'day': ?day,
            'year': ?year,
            'note': ?note,
          }),
        ),
      );

  Future<bool> deleteBirthday(int id) => run(() => arca.deleteBirthday(id: id));

  Future<bool> addTrackedDate({
    required String title,
    required String date,
    String? project,
    String? note,
  }) =>
      run(
        () => arca.addTrackedDate(
          input: jsonEncode({
            'title': title,
            'date': date,
            'project': ?project,
            'note': ?note,
          }),
        ),
      );

  Future<bool> editTrackedDate(
    int id, {
    String? title,
    String? date,
    String? project,
    String? note,
  }) =>
      run(
        () => arca.editTrackedDate(
          id: id,
          changes: jsonEncode({
            'title': ?title,
            'date': ?date,
            'project': ?project,
            'note': ?note,
          }),
        ),
      );

  Future<bool> deleteTrackedDate(int id) => run(() => arca.deleteTrackedDate(id: id));

  Future<List<HistoryView>> history() async =>
      (jsonDecode(await arca.history()) as List).map((e) => HistoryView.fromJson(e)).toList();

  Future<ChangelogView> changelog() async => ChangelogView.fromJson(jsonDecode(await arca.changelog()));

  Future<void> markChangelogSeen([String? version]) async {
    await arca.markChangelogSeen(version: version);
    if (hasUnreadChangelog) {
      hasUnreadChangelog = false;
      notifyListeners();
    }
  }

  Future<List<StatusSnapshot>> statusSnapshots() async =>
      (jsonDecode(await arca.statusSnapshots()) as List).map((e) => StatusSnapshot.fromJson(e)).toList();

  Future<AgentTime> agentTime() async => AgentTime.fromJson(jsonDecode(await arca.agentTime()));

  /// Cotas que os gráficos deste aparelho não mostram (agente ou `agente|janela`).
  Future<List<String>> usageHidden() async => List<String>.from(jsonDecode(await arca.usageHidden()));
  Future<List<String>> setUsageHidden(List<String> keys) async =>
      List<String>.from(jsonDecode(await arca.setUsageHidden(keys: jsonEncode(keys))));

  Future<List<UsageSample>> usageSamples(int days) async =>
      (jsonDecode(await arca.usageSamples(days: days)) as List).map((e) => UsageSample.fromJson(e)).toList();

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
        if (!quiet) error = failed.map((r) => '${r['peer']}: ${r['error']}').join('\n');
      }
      await attention.afterSync(results, visible: _visible);
    } catch (e) {
      lastSyncOk = false;
      if (!quiet) error = '$e';
    } finally {
      syncing = false;
      await loadPeers();
      await reload();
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
