import 'dart:io';

import 'package:device_info_plus/device_info_plus.dart';
import 'package:flutter/material.dart';
import 'package:ota_update/ota_update.dart';
import 'package:path_provider/path_provider.dart';

import 'attention.dart';
import 'changelog.dart';
import 'decisions.dart';
import 'models.dart';
import 'screens.dart';
import 'src/rust/api/arca.dart' as arca;
import 'src/rust/frb_generated.dart';
import 'store.dart';
import 'theme.dart';
import 'updater.dart';

Future<void> _openCore() async {
  WidgetsFlutterBinding.ensureInitialized();
  await RustLib.init();
  // ARCA_DB aponta para outro banco (testes no desktop); no celular vale a pasta do app.
  final custom = Platform.environment['ARCA_DB'];
  final path = custom ?? '${(await getApplicationDocumentsDirectory()).path}/arca.db';
  await arca.openDatabase(path: path);
}

/// Entrada do motor sem tela que o Android sobe com o app fechado (`AttentionWorker`, Attention.kt).
@pragma('vm:entry-point')
Future<void> backgroundSync() async {
  const bridge = AttentionBridge();
  try {
    await _openCore();
    await syncInBackground(bridge);
  } catch (_) {
    // A próxima rodada tenta de novo.
  } finally {
    await bridge.done();
  }
}

Future<void> main() async {
  await _openCore();
  // O PC mostra o celular pelo modelo ("Pixel 8") na lista de aparelhos sincronizados.
  if (Platform.isAndroid) {
    try {
      await arca.setDeviceName(name: (await DeviceInfoPlugin().androidInfo).model);
    } catch (_) {}
  }

  final store = ArcaStore();
  await store.start();
  runApp(ArcaApp(store: store));
}

int agentsAttentionCount(Board? board) =>
    board == null
        ? 0
        : board.suggestions.length +
            board.pendingDecisions.length +
            board.sessions.where((s) => s.activity == 'waiting' && s.isRecent).length;

class ArcaApp extends StatelessWidget {
  final ArcaStore store;
  const ArcaApp({super.key, required this.store});

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: store,
      builder: (context, _) => MaterialApp(
        title: 'Arca4agents',
        debugShowCheckedModeBanner: false,
        theme: arcaTheme(Brightness.light),
        darkTheme: arcaTheme(Brightness.dark),
        themeMode: store.themeMode,
        home: HomeScreen(store: store),
      ),
    );
  }
}

class HomeScreen extends StatefulWidget {
  final ArcaStore store;
  const HomeScreen({super.key, required this.store});

  @override
  State<HomeScreen> createState() => _HomeScreenState();
}

class _HomeScreenState extends State<HomeScreen> {
  int section = 0;
  String datesTab = 'upcoming'; // 0 tarefas, 1 datas, 2 agentes, 3 mais
  String list = 'CART';
  AppUpdate? update;
  String? updateStatus;
  bool _pendingNewTaskSheet = false;

  ArcaStore get store => widget.store;

  @override
  void initState() {
    super.initState();
    store.widgetBridge.listenRoutes(_handleWidgetRoute);
    store.widgetBridge.consumePendingRoute().then((route) {
      if (mounted && route != null && route.isNotEmpty) {
        _handleWidgetRoute(route);
      }
    });
    store.addListener(_maybeOpenPendingTaskSheet);
    AppUpdate.check().then((u) => mounted ? setState(() => update = u) : null);
  }

  @override
  void dispose() {
    store.removeListener(_maybeOpenPendingTaskSheet);
    store.widgetBridge.disposeListener();
    super.dispose();
  }

  void _maybeOpenPendingTaskSheet() {
    if (!_pendingNewTaskSheet || !mounted || store.board == null) return;
    _pendingNewTaskSheet = false;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && store.board != null) {
        showTaskSheet(context, store);
      }
    });
  }

  void _handleWidgetRoute(String route) {
    if (!mounted) return;
    switch (route) {
      case 'cart':
        setState(() {
          section = 0;
          list = 'CART';
        });
      case 'done':
        setState(() {
          section = 0;
          list = 'DONE';
        });
      case 'new_task':
        setState(() {
          section = 0;
          list = 'CART';
        });
        _pendingNewTaskSheet = true;
        _maybeOpenPendingTaskSheet();
      case 'dates':
        setState(() => section = 1);
      case 'agents':
        _openAgents();
      case _ when route.startsWith('decision:'):
        final id = int.tryParse(route.substring('decision:'.length));
        _openAgents();
        if (id != null) {
          Navigator.of(context).push(
            MaterialPageRoute<void>(builder: (_) => DecisionDetailScreen(store: store, decisionId: id)),
          );
        }
    }
  }

  /// Vai para a aba Agentes mesmo com outra tela aberta por cima.
  void _openAgents() {
    Navigator.of(context).popUntil((r) => r.isFirst);
    setState(() => section = 2);
  }

  void installUpdate() {
    setState(() => updateStatus = 'baixando…');
    update!.install().listen(
      (event) => setState(() => updateStatus = switch (event.status) {
            OtaStatus.DOWNLOADING => 'baixando ${event.value ?? ''}%',
            OtaStatus.INSTALLING || OtaStatus.INSTALLATION_DONE => 'abrindo o instalador…',
            OtaStatus.CHECKSUM_ERROR => 'o arquivo baixado não confere; tente de novo',
            _ => 'falhou (${event.status.name}); tente de novo',
          }),
      onError: (e) => setState(() => updateStatus = 'falhou: $e'),
    );
  }

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return ListenableBuilder(
      listenable: store,
      builder: (context, _) {
        final board = store.board;
        final attention = agentsAttentionCount(board);
        return Scaffold(
          body: SafeArea(
            bottom: false,
            child: Column(
              children: [
                if (update != null)
                  Notice(
                    text: updateStatus ?? 'Nova versão ${update!.version} disponível.',
                    onTap: () => openChangelog(
                      context,
                      store,
                      availableUpdate: update,
                      onInstallUpdate: updateStatus == null ? installUpdate : null,
                    ),
                    actions: [
                      TextButton(
                        onPressed: () => openChangelog(
                          context,
                          store,
                          availableUpdate: update,
                          onInstallUpdate: updateStatus == null ? installUpdate : null,
                        ),
                        child: const Text('Novidades'),
                      ),
                      TextButton(onPressed: () => setState(() => update = null), child: const Text('Depois')),
                      TextButton(onPressed: updateStatus == null ? installUpdate : null, child: Text('Atualizar', style: TextStyle(color: c.accent, fontWeight: FontWeight.w600))),
                    ],
                  ),
                if (store.error != null)
                  Notice(
                    text: store.error!,
                    warning: true,
                    actions: [TextButton(onPressed: store.clearError, child: const Text('OK'))],
                  ),
                Expanded(
                  child: board == null
                      ? const Center(child: CircularProgressIndicator())
                      : switch (section) {
                          0 => TasksScreen(
                              store: store,
                              board: board,
                              list: list,
                              onList: (v) => setState(() => list = v),
                              onAttention: () => setState(() => section = 2),
                              onOpenDates: () => setState(() => section = 1),
                            ),
                          1 => DatesScreen(
                              store: store,
                              board: board,
                              tab: datesTab,
                              onTab: (v) => setState(() => datesTab = v),
                            ),
                          2 => AgentsScreen(store: store, board: board),
                          _ => MoreScreen(
                              store: store,
                              availableUpdate: update,
                              onInstallUpdate: update != null && updateStatus == null ? installUpdate : null,
                            ),
                        },
                ),
              ],
            ),
          ),
          floatingActionButton: (section == 0 || section == 1) && board != null
              ? FloatingActionButton(
                  tooltip: section == 0
                      ? 'Nova tarefa'
                      : (datesTab == 'birthdays' ? 'Novo aniversário' : 'Nova data'),
                  onPressed: () {
                    if (section == 0) {
                      showTaskSheet(context, store);
                    } else if (datesTab == 'birthdays') {
                      showBirthdaySheet(context, store);
                    } else {
                      showTrackedDateSheet(context, store);
                    }
                  },
                  child: const Icon(Icons.add, size: 26),
                )
              : null,
          bottomNavigationBar: NavigationBar(
            selectedIndex: section,
            onDestinationSelected: (i) => setState(() => section = i),
            height: 68,
            destinations: [
              const NavigationDestination(icon: Icon(Icons.format_list_bulleted), label: 'Tarefas'),
              NavigationDestination(
                icon: Badge(
                  isLabelVisible: board != null && board.upcomingSoon.any((i) => i.dueState == 'overdue' || i.dueState == 'today'),
                  backgroundColor: c.attentionDot,
                  child: const Icon(Icons.event_outlined),
                ),
                label: 'Datas',
              ),
              NavigationDestination(
                icon: Badge(
                  isLabelVisible: attention > 0,
                  backgroundColor: c.attentionDot,
                  label: Text('$attention'),
                  child: const Icon(Icons.smart_toy_outlined),
                ),
                label: 'Agentes',
              ),
              NavigationDestination(
                icon: Badge(
                  isLabelVisible: store.hasUnreadChangelog,
                  backgroundColor: c.attentionDot,
                  child: const Icon(Icons.more_horiz),
                ),
                label: 'Mais',
              ),
            ],
          ),
        );
      },
    );
  }
}

/// Faixa de aviso no topo (atualização, erro).
class Notice extends StatelessWidget {
  final String text;
  final bool warning;
  final VoidCallback? onTap;
  final List<Widget> actions;
  const Notice({super.key, required this.text, this.warning = false, this.onTap, this.actions = const []});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final label = Text(text, style: TextStyle(fontSize: 13, color: warning ? c.attention : c.accent));
    return Container(
      width: double.infinity,
      margin: const EdgeInsets.fromLTRB(16, 8, 16, 0),
      padding: const EdgeInsets.fromLTRB(14, 6, 6, 6),
      decoration: BoxDecoration(color: warning ? c.attentionTint : c.accentTint, borderRadius: BorderRadius.circular(12)),
      child: Row(children: [
        Expanded(
          child: onTap == null ? label : GestureDetector(onTap: onTap, child: label),
        ),
        ...actions,
      ]),
    );
  }
}
