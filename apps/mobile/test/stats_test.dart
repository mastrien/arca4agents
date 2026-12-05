// Gráfico "Concluídas por dia e projeto": num celular estreito, um dia com vários projetos (e
// nomes longos) não estoura o layout, nem nas colunas empilhadas nem no detalhe do dia tocado.
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/models.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/stats.dart';
import 'package:mobile/store.dart';
import 'package:mobile/theme.dart';

const _today = '2026-12-04';

Map<String, dynamic> _done(int id, String? project) => {
      'id': id,
      'title': 'tarefa $id',
      'status': 'DONE',
      'daily': false,
      'due_date': null,
      'due_label': null,
      'due_state': null,
      'project': project,
      'agent': null,
      'working_agents': <String>[],
      'done_time': '10:00',
    };

/// Store falso: as concluídas de hoje, uma por projeto (a primeira sem projeto), mais `history`.
class _FakeStore extends ArcaStore {
  final int projects;
  final List<HistoryView> past;
  _FakeStore(this.projects, {this.past = const []});

  @override
  Future<List<HistoryView>> history() async => past;
  @override
  Future<List<StatusSnapshot>> statusSnapshots() async => [];
  @override
  Future<Board> boardAll() async => Board.fromJson({
        'today': _today,
        'shelf': [],
        'cart': [],
        'suggestions': [],
        'projects': [],
        'sessions': [],
        'window_minutes': 10,
        'done': [for (var i = 0; i < projects; i++) _done(i, i == 0 ? null : 'projeto-com-nome-bem-longo-$i')],
      });
  @override
  Future<List<UsageSample>> usageSamples(int days) async => [];
  @override
  Future<List<String>> usageHidden() async => [];
}

void main() {
  for (final projects in [2, 6]) {
    testWidgets('dia com $projects projetos cabe na tela', (tester) async {
      tester.view.physicalSize = const Size(360 * 3, 3000 * 3);
      tester.view.devicePixelRatio = 3;
      addTearDown(tester.view.reset);

      await tester.pumpWidget(MaterialApp(theme: arcaTheme(Brightness.light), home: StatsScreen(store: _FakeStore(projects))));
      await tester.pumpAndSettle();
      // Colunas empilhadas no topo da escala: os respiros entre as fatias não podem passar da altura.
      expect(tester.takeException(), isNull);

      final hint = find.text('Toque numa coluna para ver os projetos.');
      expect(hint, findsOneWidget);
      final panel = find.ancestor(of: hint, matching: find.byType(Panel)).first;
      await tester.tap(find.descendant(of: panel, matching: find.byType(GestureDetector)).last); // hoje
      await tester.pumpAndSettle();

      expect(find.text('sex, 04/12 · $projects concluídas'), findsOneWidget);
      final inPanel = find.ancestor(of: find.text('sex, 04/12 · $projects concluídas'), matching: find.byType(Panel)).first;
      // Cada projeto aparece na legenda e no detalhe do dia.
      expect(find.descendant(of: inPanel, matching: find.textContaining('projeto-com-nome-bem-longo-')), findsNWidgets(2 * (projects - 1)));
      expect(find.descendant(of: inPanel, matching: find.text('sem projeto ')), findsOneWidget);
      // Detalhe com vários projetos e nomes longos: cresce e corta com reticências.
      expect(tester.takeException(), isNull);
    });
  }

  test('cores distintas no gráfico, mesmo quando o hash dos nomes colide', () {
    // Nomes reais: Faculdade, IFVest e Iniciação científica caem na mesma cor; arca4agents e Argy também.
    const names = ['Faculdade', 'IFVest', 'Iniciação científica', 'arca4agents', 'Argy'];
    expect(projectColor('Faculdade'), projectColor('IFVest'));
    expect(projectColor('arca4agents'), projectColor('Argy'));
    final colors = distinctProjectColors(names);
    expect(colors.toSet().length, names.length);
    // Quem chega primeiro (o maior) fica com a cor de sempre.
    expect(colors[0], projectColor('Faculdade'));
    expect(colors[3], projectColor('arca4agents'));
    expect(colors, isNot(contains(const Color(0xFF5A615C))), reason: 'cinza reservado para outros/sem projeto');
  });

  HistoryView past(String date, String? project) =>
      HistoryView.fromJson({'title': 't', 'daily': false, 'date': date, 'project': project, 'agent': null});

  testWidgets('legenda em ordem de volume, filtro por projeto e agrupamento por semana', (tester) async {
    tester.view.physicalSize = const Size(360 * 3, 3000 * 3);
    tester.view.devicePixelRatio = 3;
    addTearDown(tester.view.reset);
    final store = _FakeStore(0, past: [
      for (final d in ['2026-12-01', '2026-12-02', '2026-12-03']) past(d, 'Zeta'), // 3: o maior, embaixo
      past('2026-12-03', 'Alfa'),
      for (final (i, name) in ['p1', 'p2', 'p3', 'p4', 'p5', 'p6'].indexed) past('2026-12-0${i % 3 + 1}', name),
    ]);
    await tester.pumpWidget(MaterialApp(theme: arcaTheme(Brightness.light), home: StatsScreen(store: store)));
    await tester.pumpAndSettle();

    // Pelo título: a dica "Toque numa coluna…" some depois do toque.
    final panel = find.ancestor(of: find.text('Projetos ao longo do tempo'), matching: find.byType(Panel)).first;
    Finder inPanel(Finder f) => find.descendant(of: panel, matching: f);
    // 8 projetos: os 5 maiores com cor própria, o resto em "outros".
    expect(inPanel(find.text('outros (3)')), findsOneWidget);
    final zeta = tester.getTopLeft(inPanel(find.text('Zeta')));
    final alfa = tester.getTopLeft(inPanel(find.text('Alfa')));
    expect(zeta.dy < alfa.dy || (zeta.dy == alfa.dy && zeta.dx < alfa.dx), isTrue, reason: 'Zeta (3) vem antes de Alfa (1)');

    // Coluna de 03/12, a penúltima (os 30 dias terminam em 04/12): Zeta, Alfa, p3 e p6. As
    // colunas são os últimos GestureDetector do painel (antes vêm a legenda e o seletor).
    final bars = inPanel(find.byType(GestureDetector));
    await tester.tap(bars.at(bars.evaluate().length - 2));
    await tester.pumpAndSettle();
    expect(inPanel(find.text('qui, 03/12 · 4 concluídas')), findsOneWidget);

    // Ocultar Zeta tira ele do total e do detalhe.
    await tester.tap(inPanel(find.text('Zeta')));
    await tester.pumpAndSettle();
    expect(inPanel(find.text('qui, 03/12 · 3 concluídas')), findsOneWidget);
    expect(inPanel(find.text('Zeta ')), findsNothing);

    // Por semana: 12 colunas, e a última é a semana de 30/11.
    await tester.tap(inPanel(find.text('Semana')));
    await tester.pumpAndSettle();
    await tester.tap(inPanel(find.byType(GestureDetector)).last);
    await tester.pumpAndSettle();
    expect(inPanel(find.textContaining('semana de 30/11 a 06/12 · ')), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('empate desempata ignorando maiúsculas, como no desktop', (tester) async {
    tester.view.physicalSize = const Size(360 * 3, 3000 * 3);
    tester.view.devicePixelRatio = 3;
    addTearDown(tester.view.reset);
    // Mesmo volume: "arca4agents" vem antes de "Argy" (no desktop também), e fica com a cor de sempre.
    final store = _FakeStore(0, past: [past('2026-12-02', 'Argy'), past('2026-12-02', 'arca4agents')]);
    await tester.pumpWidget(MaterialApp(theme: arcaTheme(Brightness.light), home: StatsScreen(store: store)));
    await tester.pumpAndSettle();
    final panel = find.ancestor(of: find.text('Projetos ao longo do tempo'), matching: find.byType(Panel)).first;
    final arca = tester.getTopLeft(find.descendant(of: panel, matching: find.text('arca4agents')));
    final argy = tester.getTopLeft(find.descendant(of: panel, matching: find.text('Argy')));
    expect(arca.dy < argy.dy || (arca.dy == argy.dy && arca.dx < argy.dx), isTrue);
  });
}
