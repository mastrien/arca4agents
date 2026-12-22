import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/home_widget.dart';
import 'package:mobile/main.dart';
import 'package:mobile/models.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/store.dart';
import 'package:mobile/theme.dart';

Map<String, dynamic> _task(
  int id,
  String title, {
  String status = 'CART',
  bool daily = false,
  int streak = 0,
  String? dueLabel,
  String? dueState,
  String? repeatLabel,
  String? project,
}) => {
      'id': id,
      'title': title,
      'status': status,
      'daily': daily,
      'due_date': null,
      'due_label': dueLabel,
      'due_state': dueState,
      'project': project,
      'agent': null,
      'working_agents': <String>[],
      'done_time': null,
      'streak': streak,
      'repeat_every_days': repeatLabel != null ? 15 : null,
      'repeat_anchor': null,
      'repeat_label': repeatLabel,
      'next_repeat_date': null,
    };

Map<String, dynamic> _session(
  String id,
  String agent,
  String activity, {
  String? project,
  bool isRecent = true,
}) => {
      'session_id': id,
      'agent': agent,
      'project': project,
      'cwd': '/x',
      'activity': activity,
      'activity_label': activity == 'waiting' ? 'esperando você' : 'trabalhando',
      'last_seen_label': 'há 2 min',
      'task_id': null,
      'task_title': null,
      'origin': null,
      'remote_url': null,
      'is_recent': isRecent,
    };

Map<String, dynamic> _suggestion(int id) => {
      'id': id,
      'task_id': id,
      'task_title': 'T$id',
      'agent': 'claude-code',
      'summary': 'concluir',
      'reason': null,
      'created_label': 'há 1 min',
    };

Board _emptyBoard() => Board.fromJson({
      'today': '2026-12-19',
      'shelf': [],
      'cart': [],
      'done': [],
      'sessions': [],
      'suggestions': [],
      'projects': [],
      'upcoming_soon': [],
      'window_minutes': 10,
    });

void main() {
  test('buildWidgetSnapshot trata board vazio', () {
    final snap = buildWidgetSnapshot(_emptyBoard(), now: DateTime(2026, 12, 19, 9, 5));
    expect(snap['updatedAt'], '09:05');
    expect(snap['cartCount'], 0);
    expect(snap['shelfCount'], 0);
    expect(snap['doneCount'], 0);
    expect(snap['upcomingSoonCount'], 0);
    expect(snap['pendingSuggestionsCount'], 0);
    expect(snap['waitingAgentsCount'], 0);
    expect(snap['recentSessionsCount'], 0);
    expect(snap['attentionText'], '');
    expect(snap['cartTasks'], isEmpty);
    expect(snap['sessions'], isEmpty);
  });

  test('buildWidgetSnapshot respeita limites, totais, diárias, periódicas e sessões recentes', () {
    final board = Board.fromJson({
      'today': '2026-12-19',
      'shelf': [_task(99, 'Na estante', status: 'SHELF')],
      'cart': [
        _task(1, 'Água', daily: true, streak: 7, project: 'saude'),
        _task(2, 'Filtro', repeatLabel: 'a cada 15 dias', dueLabel: 'em 3 dias', dueState: 'upcoming'),
        _task(3, 'Item 3'),
        _task(4, 'Item 4'),
        _task(5, 'Item 5'),
        _task(6, 'Item 6'),
      ],
      'done': [_task(50, 'Feita', status: 'DONE')],
      'sessions': [
        _session('s1', 'claude-code', 'waiting', project: 'arca'),
        _session('s2', 'codex', 'waiting', project: 'site'),
        _session('s3', 'antigravity', 'working', project: 'api'),
        _session('s4', 'claude-code', 'working', project: 'extra'),
        _session('old', 'claude-code', 'waiting', project: 'antigo', isRecent: false),
      ],
      'suggestions': [_suggestion(1), _suggestion(2)],
      'projects': [],
      'upcoming_soon': [
        {
          'id': 1,
          'kind': 'event',
          'title': 'Entrega',
          'date': '2026-12-20',
          'date_label': '20/12',
          'days_until': 1,
          'due_label': 'amanhã',
          'due_state': 'upcoming',
          'project': null,
          'group': null,
          'note': null,
          'task_status': null,
          'turning_age': null,
        }
      ],
      'window_minutes': 10,
    });

    final snap = buildWidgetSnapshot(board, now: DateTime(2026, 12, 19, 22, 40));
    expect(snap['updatedAt'], '22:40');
    expect(snap['cartCount'], 6);
    expect(snap['shelfCount'], 1);
    expect(snap['doneCount'], 1);
    expect(snap['upcomingSoonCount'], 1);
    expect(snap['pendingSuggestionsCount'], 2);
    expect(snap['waitingAgentsCount'], 2);
    expect(snap['recentSessionsCount'], 4);
    expect(snap['attentionText'], '2 agentes esperando você · 2 sugestões pendentes');

    final tasks = snap['cartTasks'] as List;
    expect(tasks.length, 5);
    expect(tasks[0]['daily'], isTrue);
    expect(tasks[0]['streak'], 7);
    expect(tasks[1]['repeatLabel'], 'a cada 15 dias');
    expect(tasks[1]['dueLabel'], 'em 3 dias');

    final sessions = snap['sessions'] as List;
    expect(sessions.length, 3);
    expect(sessions.any((s) => s['place'] == 'antigo'), isFalse);
  });

  test('buildWidgetSnapshot formata atenção no singular', () {
    final board = Board.fromJson({
      'today': '2026-12-19',
      'shelf': [],
      'cart': [],
      'done': [],
      'sessions': [_session('s1', 'claude-code', 'waiting')],
      'suggestions': [_suggestion(1)],
      'projects': [],
      'upcoming_soon': [],
      'window_minutes': 10,
    });
    final snap = buildWidgetSnapshot(board, now: DateTime(2026, 12, 19, 10, 0));
    expect(snap['attentionText'], 'claude-code esperando você · 1 sugestão pendente');
  });

  test('HomeWidgetBridge envia snapshot, consome rota, ouve onRoute e fixa widget', () async {
    const channel = MethodChannel('test.arca/widgets');
    final calls = <MethodCall>[];
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger.setMockMethodCallHandler(
      channel,
      (call) async {
        calls.add(call);
        if (call.method == 'consumePendingRoute') return 'agents';
        if (call.method == 'requestPinWidget') return true;
        return null;
      },
    );
    addTearDown(() => TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger.setMockMethodCallHandler(channel, null));

    final bridge = HomeWidgetBridge(channel: channel);
    await bridge.syncFromBoard(_emptyBoard(), now: DateTime(2026, 12, 19, 8, 15));
    expect(calls.first.method, 'updateWidgets');
    final decoded = jsonDecode((calls.first.arguments as Map)['snapshot'] as String) as Map<String, dynamic>;
    expect(decoded['updatedAt'], '08:15');

    expect(await bridge.consumePendingRoute(), 'agents');
    expect(await bridge.requestPinWidget('cart'), isTrue);
    expect((calls.last.arguments as Map)['kind'], 'cart');

    final received = <String>[];
    bridge.listenRoutes(received.add);
    await TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger.handlePlatformMessage(
      channel.name,
      channel.codec.encodeMethodCall(const MethodCall('onRoute', 'dates')),
      (_) {},
    );
    expect(received, ['dates']);
    bridge.disposeListener();
  });

  testWidgets('HomeScreen navega conforme rotas vindas dos widgets e abre Nova tarefa', (tester) async {
    const channel = MethodChannel('test.arca/home_routes');
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger.setMockMethodCallHandler(
      channel,
      (call) async => call.method == 'consumePendingRoute' ? 'agents' : null,
    );
    addTearDown(() => TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger.setMockMethodCallHandler(channel, null));

    final bridge = HomeWidgetBridge(channel: channel);
    final store = ArcaStore(widgetBridge: bridge)
      ..board = _emptyBoard()
      ..dates = DatesOverview.fromJson({
        'today': '2026-12-19',
        'upcoming': [],
        'birthdays': [],
      });

    await tester.pumpWidget(ArcaApp(store: store));
    await tester.pumpAndSettle();
    expect(find.byType(AgentsScreen), findsOneWidget);

    Future<void> emitRoute(String route) async {
      await TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger.handlePlatformMessage(
        channel.name,
        channel.codec.encodeMethodCall(MethodCall('onRoute', route)),
        (_) {},
      );
      await tester.pumpAndSettle();
    }

    await emitRoute('dates');
    expect(find.byType(DatesScreen), findsOneWidget);

    await emitRoute('done');
    expect(find.text('Nada concluído hoje.'), findsOneWidget);

    await emitRoute('cart');
    expect(find.textContaining('Carrinho vazio.'), findsOneWidget);

    await emitRoute('new_task');
    expect(find.text('Nova tarefa'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('MoreScreen abre sheet de widgets e trata sucesso e fallback', (tester) async {
    bool allowPin = false;
    const channel = MethodChannel('test.arca/more_widgets');
    final pinnedKinds = <String>[];
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger.setMockMethodCallHandler(
      channel,
      (call) async {
        if (call.method == 'requestPinWidget') {
          pinnedKinds.add((call.arguments as Map)['kind'] as String);
          return allowPin;
        }
        return null;
      },
    );
    addTearDown(() => TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger.setMockMethodCallHandler(channel, null));

    // Alto o bastante para a lista inteira da tela Mais caber sem rolar.
    tester.view.physicalSize = const Size(400 * 3, 1600 * 3);
    tester.view.devicePixelRatio = 3;
    addTearDown(tester.view.reset);
    final store = ArcaStore(widgetBridge: HomeWidgetBridge(channel: channel));
    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Scaffold(body: MoreScreen(store: store)),
    ));

    await tester.ensureVisible(find.text('Widgets da tela inicial'));
    await tester.tap(find.text('Widgets da tela inicial'));
    await tester.pumpAndSettle();

    expect(find.text('Arca — Carrinho'), findsOneWidget);
    expect(find.text('Arca — Agentes e resumo'), findsOneWidget);

    // Fallback quando launcher não suporta pin: fecha o sheet para não cobrir o SnackBar.
    await tester.tap(find.text('Adicionar à tela inicial').first);
    await tester.pumpAndSettle();
    expect(pinnedKinds, ['cart']);
    expect(find.text('Arca — Carrinho'), findsNothing);
    expect(find.textContaining('Adicione manualmente'), findsOneWidget);
    expect(find.textContaining('Adicione manualmente').hitTestable(), findsOneWidget);

    // Reabre e verifica sucesso fechando o bottom sheet sem SnackBar de fallback.
    await tester.ensureVisible(find.text('Widgets da tela inicial'));
    await tester.tap(find.text('Widgets da tela inicial'));
    await tester.pumpAndSettle();
    ScaffoldMessenger.of(tester.element(find.byType(MoreScreen))).hideCurrentSnackBar();
    await tester.pumpAndSettle();

    allowPin = true;
    await tester.tap(find.text('Adicionar à tela inicial').last);
    await tester.pumpAndSettle();
    expect(pinnedKinds, ['cart', 'agents']);
    expect(find.text('Arca — Agentes e resumo'), findsNothing);
    expect(find.textContaining('Adicione manualmente'), findsNothing);
    expect(tester.takeException(), isNull);
  });
}
