// Tela de agentes: sessão sem projeto mostra a origem, e sessão com Remote Control ganha o botão
// "Abrir no Claude" (no lugar do "responda no PC").
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/main.dart' show agentsAttentionCount;
import 'package:mobile/models.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/store.dart';
import 'package:mobile/theme.dart';

Map<String, dynamic> _session(
  String id,
  String activity, {
  String? project,
  String? origin,
  String? url,
  bool isRecent = true,
}) => {
      'session_id': id,
      'agent': 'claude-code',
      'project': project,
      'cwd': 'c:/x',
      'activity': activity,
      'activity_label': activity == 'waiting' ? 'esperando você' : 'trabalhando',
      'last_seen_label': 'agora há pouco',
      'task_id': null,
      'task_title': null,
      'origin': origin,
      'remote_url': url,
      'is_recent': isRecent,
    };

void main() {
  testWidgets('origem e link do Remote Control', (tester) async {
    final board = Board.fromJson({
      'today': '2026-10-31',
      'shelf': [],
      'cart': [],
      'done': [],
      'suggestions': [],
      'projects': [],
      'window_minutes': 10,
      'sessions': [
        _session('a', 'waiting', project: 'arca4agents', url: 'https://claude.ai/code/session_01X'),
        _session('b', 'working', origin: 'app Claude · sessão lateral'),
        _session('c', 'waiting', origin: '~/desktop/notas'),
      ],
    });

    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Scaffold(body: AgentsScreen(store: ArcaStore(), board: board)),
    ));

    // Com link: botão no cartão de espera e na lista; sem link: "responda no PC".
    expect(find.text('Abrir no Claude'), findsNWidgets(2));
    expect(find.textContaining('responda no PC'), findsOneWidget);
    expect(find.textContaining('~/desktop/notas'), findsWidgets);
    expect(find.textContaining('app Claude · sessão lateral'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('esconde sessões com mais de 7 dias atrás de Ver mais e alterna com Ver menos', (tester) async {
    final board = Board.fromJson({
      'today': '2026-10-31',
      'shelf': [],
      'cart': [],
      'done': [],
      'suggestions': [],
      'projects': [],
      'window_minutes': 10,
      'sessions': [
        _session('r1', 'working', project: 'recente-proj', isRecent: true),
        _session('o1', 'waiting', project: 'antigo-esperando', isRecent: false),
        _session('o2', 'working', project: 'antigo-working', isRecent: false),
      ],
    });

    expect(agentsAttentionCount(board), 0);

    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Scaffold(body: AgentsScreen(store: ArcaStore(), board: board)),
    ));

    expect(find.textContaining('recente-proj'), findsOneWidget);
    expect(find.textContaining('antigo-esperando'), findsNothing);
    expect(find.textContaining('antigo-working'), findsNothing);
    expect(find.text('Precisa de você · 1'), findsNothing);
    expect(find.text('Há 7 dias ou mais'), findsNothing);
    expect(find.text('Ver mais (2)'), findsOneWidget);

    await tester.tap(find.text('Ver mais (2)'));
    await tester.pumpAndSettle();

    expect(find.text('Há 7 dias ou mais'), findsOneWidget);
    expect(find.textContaining('antigo-esperando'), findsWidgets);
    expect(find.textContaining('antigo-working'), findsOneWidget);
    expect(find.text('Precisa de você · 1'), findsOneWidget);
    expect(find.text('Ver menos'), findsOneWidget);

    await tester.tap(find.text('Ver menos'));
    await tester.pumpAndSettle();

    expect(find.textContaining('antigo-working'), findsNothing);
    expect(find.text('Ver mais (2)'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('mostra aviso de 7 dias quando há apenas sessões antigas', (tester) async {
    final board = Board.fromJson({
      'today': '2026-10-31',
      'shelf': [],
      'cart': [],
      'done': [],
      'suggestions': [],
      'projects': [],
      'window_minutes': 10,
      'sessions': [
        _session('o1', 'working', project: 'antigo-sozinho', isRecent: false),
      ],
    });

    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Scaffold(body: AgentsScreen(store: ArcaStore(), board: board)),
    ));

    expect(find.text('Nenhuma sessão nos últimos 7 dias.'), findsOneWidget);
    expect(find.textContaining('antigo-sozinho'), findsNothing);
    expect(find.text('Ver mais (1)'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  test('SessionView.fromJson assume isRecent=true quando is_recent falta e respeita false', () {
    final omitted = _session('m1', 'working', project: 'proj')..remove('is_recent');
    expect(SessionView.fromJson(omitted).isRecent, isTrue);

    final older = _session('m2', 'working', project: 'proj', isRecent: false);
    expect(SessionView.fromJson(older).isRecent, isFalse);
  });

  testWidgets('recolhe Ver mais quando não há mais sessões antigas na atualização', (tester) async {
    Board makeBoard(List<Map<String, dynamic>> sessions) => Board.fromJson({
          'today': '2026-10-31',
          'shelf': [],
          'cart': [],
          'done': [],
          'suggestions': [],
          'projects': [],
          'window_minutes': 10,
          'sessions': sessions,
        });

    final store = ArcaStore();
    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Scaffold(
        body: AgentsScreen(
          store: store,
          board: makeBoard([
            _session('r1', 'working', project: 'recente', isRecent: true),
            _session('o1', 'working', project: 'antigo-1', isRecent: false),
          ]),
        ),
      ),
    ));

    await tester.tap(find.text('Ver mais (1)'));
    await tester.pumpAndSettle();
    expect(find.textContaining('antigo-1'), findsOneWidget);

    // Atualiza removendo todas as sessões antigas -> deve resetar _showOlder.
    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Scaffold(
        body: AgentsScreen(
          store: store,
          board: makeBoard([_session('r1', 'working', project: 'recente', isRecent: true)]),
        ),
      ),
    ));
    await tester.pumpAndSettle();

    // Volta a ter uma sessão antiga -> deve continuar recolhida ("Ver mais (1)").
    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Scaffold(
        body: AgentsScreen(
          store: store,
          board: makeBoard([
            _session('r1', 'working', project: 'recente', isRecent: true),
            _session('o2', 'working', project: 'antigo-2', isRecent: false),
          ]),
        ),
      ),
    ));
    await tester.pumpAndSettle();

    expect(find.textContaining('antigo-2'), findsNothing);
    expect(find.text('Há 7 dias ou mais'), findsNothing);
    expect(find.text('Ver mais (1)'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('TasksScreen ignora sessões antigas em waiting no banner de atenção', (tester) async {
    Board makeBoard(List<Map<String, dynamic>> sessions) => Board.fromJson({
          'today': '2026-10-31',
          'shelf': [],
          'cart': [],
          'done': [],
          'suggestions': [],
          'projects': [],
          'window_minutes': 10,
          'sessions': sessions,
        });

    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Scaffold(
        body: TasksScreen(
          store: ArcaStore(),
          board: makeBoard([_session('o1', 'waiting', project: 'antigo-proj', isRecent: false)]),
          list: 'CART',
          onList: (_) {},
          onAttention: () {},
          onOpenDates: () {},
        ),
      ),
    ));

    expect(find.textContaining('está esperando você'), findsNothing);
    expect(find.textContaining('esperando você'), findsNothing);

    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Scaffold(
        body: TasksScreen(
          store: ArcaStore(),
          board: makeBoard([
            _session('r1', 'waiting', project: 'recente-proj', isRecent: true),
            _session('o1', 'waiting', project: 'antigo-proj', isRecent: false),
          ]),
          list: 'CART',
          onList: (_) {},
          onAttention: () {},
          onOpenDates: () {},
        ),
      ),
    ));

    expect(find.textContaining('está esperando você'), findsOneWidget);
    expect(find.textContaining('e mais 1 esperando você'), findsNothing);
    expect(find.textContaining('recente-proj'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });
}
