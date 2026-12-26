import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/decisions.dart';
import 'package:mobile/home_widget.dart';
import 'package:mobile/main.dart';
import 'package:mobile/models.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/store.dart';
import 'package:mobile/theme.dart';

const _png1x1Base64 =
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR412P4z8AAAAMBAQAY3Y2wAAAAAElFTkSuQmCC';

Map<String, dynamic> _summaryJson({
  required int id,
  required String title,
  String kind = 'ALTERNATIVES',
  bool allowMultiple = false,
  String state = 'PENDING',
  String? project = 'arca4agents',
  bool hasMermaid = false,
  bool hasImage = false,
  bool? approved,
}) =>
    {
      'id': id,
      'title': title,
      'kind': kind,
      'allow_multiple': allowMultiple,
      'state': state,
      'project': project,
      'task_id': null,
      'task_title': null,
      'agent': 'claude-code',
      'created_by': 'agent:claude-code',
      'created_label': 'agora',
      'decided_label': state == 'DECIDED' ? 'agora' : null,
      'attachment_count': (hasMermaid ? 1 : 0) + (hasImage ? 1 : 0),
      'has_mermaid': hasMermaid,
      'has_image': hasImage,
      'approved': approved,
      'selected_count': 0,
      'has_notes': false,
    };

Map<String, dynamic> _detailJson({
  required int id,
  required String title,
  String kind = 'ALTERNATIVES',
  bool allowMultiple = false,
  String state = 'PENDING',
  List<String> selectedOptions = const [],
  bool? approved,
  String? notes,
  List<Map<String, dynamic>> options = const [],
  List<Map<String, dynamic>> attachments = const [],
}) =>
    {
      'id': id,
      'title': title,
      'context': 'Contexto detalhado para ajudar na decisão.',
      'kind': kind,
      'allow_multiple': allowMultiple,
      'options': options,
      'state': state,
      'selected_options': selectedOptions,
      'approved': approved,
      'notes': notes,
      'project': 'arca4agents',
      'task_id': 448,
      'task_title': 'Módulo de decisão',
      'agent': 'claude-code',
      'created_by': 'agent:claude-code',
      'created_label': 'agora',
      'decided_label': state == 'DECIDED' ? 'agora' : null,
      'attachments': attachments,
    };

class _FakeDecisionsStore extends ArcaStore {
  final Map<int, Map<String, dynamic>> _items;
  final List<Map<String, dynamic>> resolvedCalls = [];
  int reopenCalls = 0;

  _FakeDecisionsStore(this._items);

  @override
  Future<void> reload() async {
    notifyListeners();
  }

  @override
  Future<List<DecisionSummaryView>> listDecisions({String? project, bool includeAll = false}) async {
    final rows = <DecisionSummaryView>[];
    for (final raw in _items.values) {
      if (!includeAll && raw['state'] != 'PENDING') continue;
      if (project != null && raw['project'] != project) continue;
      final atts = raw['attachments'] as List? ?? const [];
      rows.add(DecisionSummaryView.fromJson({
        ...raw,
        'attachment_count': atts.length,
        'has_mermaid': atts.any((a) => (a as Map)['kind'] == 'MERMAID'),
        'has_image': atts.any((a) => (a as Map)['kind'] == 'IMAGE'),
        'selected_count': (raw['selected_options'] as List? ?? const []).length,
        'has_notes': raw['notes'] != null && '${raw['notes']}'.trim().isNotEmpty,
      }));
    }
    return rows;
  }

  @override
  Future<DecisionView> getDecision(int id) async {
    return DecisionView.fromJson(_items[id]!);
  }

  @override
  Future<DecisionView> resolveDecision(
    int id, {
    List<String> selectedOptions = const [],
    bool? approved,
    String? notes,
  }) async {
    resolvedCalls.add({
      'id': id,
      'selected_options': selectedOptions,
      'approved': approved,
      'notes': notes,
    });
    final cur = _items[id]!;
    cur['state'] = 'DECIDED';
    cur['selected_options'] = selectedOptions;
    cur['approved'] = approved;
    cur['notes'] = notes;
    cur['decided_label'] = 'agora';
    return DecisionView.fromJson(cur);
  }

  @override
  Future<DecisionView> reopenDecision(int id) async {
    reopenCalls++;
    final cur = _items[id]!;
    cur['state'] = 'PENDING';
    cur['selected_options'] = <String>[];
    cur['approved'] = null;
    cur['notes'] = null;
    cur['decided_label'] = null;
    return DecisionView.fromJson(cur);
  }
}

Board _boardWithDecisions(List<Map<String, dynamic>>? pendingDecisions) => Board.fromJson({
      'today': '2026-12-19',
      'shelf': [],
      'cart': [],
      'done': [],
      'sessions': [],
      'suggestions': [],
      'pending_decisions': ?pendingDecisions,
      'projects': [],
      'upcoming_soon': [],
      'window_minutes': 10,
    });

void main() {
  test('Board.fromJson aceita ausência de pending_decisions e parseia quando presente', () {
    final legacy = _boardWithDecisions(null);
    expect(legacy.pendingDecisions, isEmpty);

    final withOne = _boardWithDecisions([
      _summaryJson(id: 1, title: 'Usar Mermaid?', kind: 'APPROVAL', hasMermaid: true),
    ]);
    expect(withOne.pendingDecisions.length, 1);
    expect(withOne.pendingDecisions.first.title, 'Usar Mermaid?');
    expect(withOne.pendingDecisions.first.hasMermaid, isTrue);
  });

  test('agentsAttentionCount e buildWidgetSnapshot incluem decisões pendentes (singular e plural)', () {
    final one = _boardWithDecisions([_summaryJson(id: 1, title: 'D1')]);
    expect(agentsAttentionCount(one), 1);
    final snap1 = buildWidgetSnapshot(one, now: DateTime(2026, 12, 19, 10, 0));
    expect(snap1['pendingDecisionsCount'], 1);
    expect(snap1['attentionText'], '1 decisão pendente');

    final two = _boardWithDecisions([
      _summaryJson(id: 1, title: 'D1'),
      _summaryJson(id: 2, title: 'D2'),
    ]);
    expect(agentsAttentionCount(two), 2);
    final snap2 = buildWidgetSnapshot(two, now: DateTime(2026, 12, 19, 10, 0));
    expect(snap2['pendingDecisionsCount'], 2);
    expect(snap2['attentionText'], '2 decisões pendentes');
  });

  testWidgets('AgentsScreen mostra decisões pendentes e abre DecisionsScreen', (tester) async {
    final store = _FakeDecisionsStore({
      1: _detailJson(id: 1, title: 'Escolher banco', options: [
        {'id': 'a', 'label': 'SQLite', 'recommended': true},
        {'id': 'b', 'label': 'Postgres', 'recommended': false},
      ]),
      2: _detailJson(id: 2, title: 'Decisão antiga', kind: 'APPROVAL', state: 'DECIDED', approved: true),
    });
    final board = _boardWithDecisions([_summaryJson(id: 1, title: 'Escolher banco')]);

    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Scaffold(body: AgentsScreen(store: store, board: board)),
    ));
    await tester.pumpAndSettle();

    expect(find.text('Precisa de você · 1'), findsOneWidget);
    expect(find.text('Escolher banco'), findsOneWidget);

    await tester.tap(find.text('Decisões'));
    await tester.pumpAndSettle();

    expect(find.byType(DecisionsScreen), findsOneWidget);
    expect(find.text('Escolher banco'), findsOneWidget);
    expect(find.text('Decisão antiga'), findsNothing);

    await tester.tap(find.text('Resolvidas'));
    await tester.pumpAndSettle();
    expect(find.text('Decisão antiga'), findsOneWidget);
    expect(find.text('Escolher banco'), findsNothing);

    await tester.tap(find.text('Todas'));
    await tester.pumpAndSettle();
    expect(find.text('Escolher banco'), findsOneWidget);
    expect(find.text('Decisão antiga'), findsOneWidget);
  });

  testWidgets('DecisionDetailScreen suporta escolha única, livre por notas, edição e reabertura', (tester) async {
    final store = _FakeDecisionsStore({
      1: _detailJson(
        id: 1,
        title: 'Parser',
        options: [
          {'id': 'nom', 'label': 'Nom', 'description': 'Combinator', 'recommended': true},
          {'id': 'manual', 'label': 'Manual', 'recommended': false},
        ],
        attachments: [
          {'id': 10, 'kind': 'MERMAID', 'label': 'Fluxo', 'content_text': 'graph TD; A-->B'},
          {'id': 11, 'kind': 'IMAGE', 'label': 'Captura', 'mime_type': 'image/png', 'data_base64': _png1x1Base64},
        ],
      ),
    });

    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: DecisionDetailScreen(store: store, decisionId: 1),
    ));
    await tester.pumpAndSettle();

    // Mermaid usa AndroidView com ValueKey(code|isDark|fullscreen) no Android e exibe código ao alternar.
    expect(find.text('Fluxo'), findsOneWidget);
    final androidView = tester.widget<AndroidView>(find.byType(AndroidView));
    expect(androidView.key, const ValueKey('graph TD; A-->B|false|false'));
    expect(find.text('Deslize na horizontal ou toque em Ampliar'), findsOneWidget);

    // Alterna para visualização do código Mermaid.
    await tester.tap(find.text('Ver código'));
    await tester.pumpAndSettle();
    expect(find.text('Ver diagrama'), findsOneWidget);
    expect(find.text('graph TD; A-->B'), findsOneWidget);

    // Helper para rolar o ListView principal até widgets lazy fora da viewport.
    final listScroll = find.byType(Scrollable).first;
    Future<void> scrollTo(Finder f) async {
      if (f.evaluate().isEmpty) {
        await tester.scrollUntilVisible(f, 200, scrollable: listScroll);
      }
      await tester.ensureVisible(f);
      await tester.pumpAndSettle();
    }

    // Rola até a imagem 1x1 PNG dentro do ListView.
    await scrollTo(find.byType(Image));
    expect(find.byType(Image), findsOneWidget);
    expect(base64Decode(_png1x1Base64).length, 69);

    // Responde apenas com texto livre.
    await scrollTo(find.byType(TextField));
    await tester.enterText(find.byType(TextField), 'Prefiro winnow');
    await tester.pumpAndSettle();
    await scrollTo(find.text('Registrar decisão'));
    await tester.tap(find.text('Registrar decisão'));
    await tester.pumpAndSettle();

    expect(store.resolvedCalls.last['selected_options'], isEmpty);
    expect(store.resolvedCalls.last['notes'], 'Prefiro winnow');
    expect(find.text('Resposta livre via anotações'), findsOneWidget);

    // Editar decisão selecionando alternativa única.
    await scrollTo(find.text('Editar decisão'));
    await tester.tap(find.text('Editar decisão'));
    await tester.pumpAndSettle();
    await scrollTo(find.text('Nom'));
    await tester.tap(find.text('Nom'));
    await tester.pumpAndSettle();
    await scrollTo(find.text('Registrar decisão'));
    await tester.tap(find.text('Registrar decisão'));
    await tester.pumpAndSettle();

    expect(store.resolvedCalls.last['selected_options'], ['nom']);
    expect(find.text('• Nom'), findsOneWidget);

    // Reabrir.
    await scrollTo(find.text('Reabrir'));
    await tester.tap(find.text('Reabrir'));
    await tester.pumpAndSettle();
    expect(store.reopenCalls, 1);
    await scrollTo(find.text('Registrar decisão'));
    expect(find.text('Registrar decisão'), findsOneWidget);
  });

  testWidgets('DecisionDetailScreen suporta múltipla escolha e aprovação/rejeição', (tester) async {
    final store = _FakeDecisionsStore({
      1: _detailJson(
        id: 1,
        title: 'Recursos',
        allowMultiple: true,
        options: [
          {'id': 'a', 'label': 'Alpha', 'recommended': false},
          {'id': 'b', 'label': 'Beta', 'recommended': true},
        ],
      ),
      2: _detailJson(id: 2, title: 'Aprovar PR?', kind: 'APPROVAL'),
    });

    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: DecisionDetailScreen(store: store, decisionId: 1),
    ));
    await tester.pumpAndSettle();

    await tester.ensureVisible(find.text('Alpha'));
    await tester.tap(find.text('Alpha'));
    await tester.ensureVisible(find.text('Beta'));
    await tester.tap(find.text('Beta'));
    await tester.pumpAndSettle();
    await tester.ensureVisible(find.text('Registrar decisão'));
    await tester.tap(find.text('Registrar decisão'));
    await tester.pumpAndSettle();
    expect(store.resolvedCalls.last['selected_options'], ['a', 'b']);

    // Testa aprovação/rejeição.
    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: DecisionDetailScreen(key: const ValueKey(2), store: store, decisionId: 2),
    ));
    await tester.pumpAndSettle();
    await tester.ensureVisible(find.text('Rejeitar'));
    await tester.tap(find.text('Rejeitar'));
    await tester.pumpAndSettle();
    expect(store.resolvedCalls.last['approved'], isFalse);
    expect(find.text('Rejeitada'), findsOneWidget);
  });

  testWidgets('Mermaid recria AndroidView ao trocar tema e imagem base64 inválida não quebra', (tester) async {
    final store = _FakeDecisionsStore({
      1: _detailJson(
        id: 1,
        title: 'Tema e imagem',
        attachments: [
          {'id': 1, 'kind': 'MERMAID', 'label': 'D', 'content_text': 'graph LR; X-->Y'},
          {'id': 2, 'kind': 'IMAGE', 'label': 'Quebrada', 'mime_type': 'image/png', 'data_base64': '%%%invalido%%%'},
        ],
      ),
    });

    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: DecisionDetailScreen(store: store, decisionId: 1),
    ));
    await tester.pumpAndSettle();
    expect(tester.widget<AndroidView>(find.byType(AndroidView)).key, const ValueKey('graph LR; X-->Y|false|false'));
    await tester.scrollUntilVisible(find.text('Imagem inválida: Quebrada'), 200, scrollable: find.byType(Scrollable).first);
    expect(find.text('Imagem inválida: Quebrada'), findsOneWidget);

    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.dark),
      home: DecisionDetailScreen(store: store, decisionId: 1),
    ));
    await tester.pumpAndSettle();
    expect(tester.widget<AndroidView>(find.byType(AndroidView)).key, const ValueKey('graph LR; X-->Y|true|false'));
    expect(tester.takeException(), isNull);
  });

  testWidgets('Mermaid inline/tela cheia: creationParams, gestos e orientação restaurada', (tester) async {
    final orientationCalls = <List<dynamic>>[];
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(SystemChannels.platform, (call) async {
      if (call.method == 'SystemChrome.setPreferredOrientations') {
        orientationCalls.add(List<dynamic>.from(call.arguments as List));
      }
      return null;
    });
    addTearDown(() => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(SystemChannels.platform, null));

    final store = _FakeDecisionsStore({
      1: _detailJson(id: 1, title: 'Largo', attachments: [
        {'id': 1, 'kind': 'MERMAID', 'label': 'D', 'content_text': 'graph LR; X-->Y'},
      ]),
    });
    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: DecisionDetailScreen(store: store, decisionId: 1),
    ));
    await tester.pumpAndSettle();

    final inline = tester.widget<AndroidView>(find.byType(AndroidView));
    expect((inline.creationParams as Map)['fullscreen'], isFalse);
    expect(inline.gestureRecognizers!.map((f) => f.type.toString()).join(), contains('HorizontalDragGestureRecognizer'));
    expect(inline.gestureRecognizers!.length, 1);

    await tester.tap(find.byTooltip('Ampliar'));
    await tester.pumpAndSettle();
    final full = tester.widget<AndroidView>(find.byType(AndroidView));
    expect(full.key, const ValueKey('graph LR; X-->Y|false|true'));
    expect((full.creationParams as Map)['fullscreen'], isTrue);
    expect(full.gestureRecognizers!.map((f) => f.type.toString()).join(), contains('EagerGestureRecognizer'));

    await tester.tap(find.byTooltip('Girar tela'));
    await tester.pumpAndSettle();
    expect(orientationCalls.last, ['DeviceOrientation.landscapeLeft', 'DeviceOrientation.landscapeRight']);

    tester.state<NavigatorState>(find.byType(Navigator)).pop();
    await tester.pumpAndSettle();
    expect(orientationCalls.last, isEmpty);
    expect(tester.takeException(), isNull);
  });
}
