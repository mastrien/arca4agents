// Aba Agentes: modo de seleção múltipla que copia tarefas numa mensagem para colar no agente.
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/models.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/store.dart';
import 'package:mobile/theme.dart';

Map<String, dynamic> _task(int id, String title, String status, {String? project, String? due, String? dueLabel, bool daily = false}) => {
      'id': id,
      'title': title,
      'status': status,
      'daily': daily,
      'due_date': due,
      'due_label': dueLabel,
      'due_state': null,
      'project': project,
      'agent': null,
      'working_agents': <String>[],
      'done_time': null,
    };

Map<String, dynamic> _boardJson() => {
      'today': '2026-12-04',
      'shelf': [_task(287, 'Seleção múltipla', 'SHELF')],
      'cart': [
        _task(283, 'Silenciar projetos', 'CART', project: 'arca4agents', due: '2026-12-10', dueLabel: 'em 6 dias'),
        _task(12, 'Ler 10 páginas', 'CART', daily: true),
      ],
      'done': [],
      'suggestions': [],
      'projects': [],
      'sessions': [],
      'window_minutes': 10,
    };

Board _board() => Board.fromJson(_boardJson());

void main() {
  test('mensagem traz id, projeto, prazo, diária e lugar de cada tarefa', () {
    final b = _board();
    expect(tasksMessage([]), '');
    expect(
      tasksMessage([b.cart[0], b.cart[1], b.shelf[0]]),
      'Tarefas do Arca (3):\n'
      '- #283 Silenciar projetos · projeto arca4agents · prazo 2026-12-10 (em 6 dias) · carrinho\n'
      '- #12 Ler 10 páginas · diária · carrinho\n'
      '- #287 Seleção múltipla · estante\n'
      '\n'
      'Os números (#) são os ids no Arca; use-os nas ferramentas do MCP arca (ex.: set_working_task, done_task).',
    );
    expect(tasksMessage([b.shelf[0]]), startsWith('Tarefa do Arca:\n- #287 '));
  });

  testWidgets('marca tarefas na aba Agentes e copia para a área de transferência', (tester) async {
    String? copied;
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(SystemChannels.platform, (call) async {
      if (call.method == 'Clipboard.setData') copied = (call.arguments as Map)['text'] as String;
      return null;
    });
    addTearDown(() => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(SystemChannels.platform, null));

    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Scaffold(body: AgentsScreen(store: ArcaStore(), board: _board())),
    ));
    await tester.tap(find.text('Passar tarefas'));
    await tester.pumpAndSettle();

    // Nada marcado: o botão de copiar fica desligado.
    expect(find.text('Marque as tarefas'), findsOneWidget);
    await tester.tap(find.text('Seleção múltipla'));
    await tester.tap(find.text('Silenciar projetos'));
    await tester.pump();
    await tester.tap(find.text('Copiar 2 para a área de transferência'));
    await tester.pumpAndSettle();

    // Ordem do quadro (carrinho, depois estante), não a ordem dos toques.
    expect(copied, startsWith('Tarefas do Arca (2):\n- #283 Silenciar projetos'));
    expect(copied, contains('\n- #287 Seleção múltipla · estante\n'));
    expect(copied, isNot(contains('#12')));
    expect(find.text('2 tarefas copiadas'), findsOneWidget);
    expect(find.text('Selecionar tarefas'), findsNothing); // voltou para a aba
  });

  testWidgets('"Todas" marca e desmarca tudo', (tester) async {
    await tester.pumpWidget(MaterialApp(theme: arcaTheme(Brightness.light), home: TaskPickerScreen(board: _board())));
    await tester.tap(find.text('Todas'));
    await tester.pump();
    expect(find.text('Copiar 3 para a área de transferência'), findsOneWidget);
    await tester.tap(find.text('Nenhuma'));
    await tester.pump();
    expect(find.text('Marque as tarefas'), findsOneWidget);
  });

  testWidgets('"Passar tarefas" fica no cabeçalho, visível mesmo com muitas sessões', (tester) async {
    tester.view.physicalSize = const Size(360 * 3, 760 * 3); // celular estreito
    tester.view.devicePixelRatio = 3;
    addTearDown(tester.view.reset);
    final json = {
      ..._boardJson(),
      'sessions': [
        for (var i = 0; i < 15; i++)
          {
            'session_id': 's$i', 'agent': 'claude-code', 'project': 'arca4agents', 'cwd': 'c:/x', 'activity': 'ended',
            'activity_label': 'encerrada', 'last_seen_label': 'há 1 h', 'task_id': null, 'task_title': null, 'origin': null, 'remote_url': null,
          },
      ],
    };
    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Scaffold(body: AgentsScreen(store: ArcaStore(), board: Board.fromJson(json))),
    ));
    final button = find.text('Passar tarefas');
    expect(button, findsOneWidget);
    expect(tester.getRect(button).top, lessThan(80), reason: 'no topo da tela, sem rolar');
    expect(tester.takeException(), isNull);
    await tester.tap(button);
    await tester.pumpAndSettle();
    expect(find.text('Selecionar tarefas'), findsOneWidget);
  });

  testWidgets('"Passar tarefas" desligado sem tarefas no carrinho e na estante', (tester) async {
    final json = {..._boardJson(), 'cart': [], 'shelf': []};
    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Scaffold(body: AgentsScreen(store: ArcaStore(), board: Board.fromJson(json))),
    ));
    await tester.tap(find.text('Passar tarefas'));
    await tester.pumpAndSettle();
    expect(find.text('Selecionar tarefas'), findsNothing);
  });
}
