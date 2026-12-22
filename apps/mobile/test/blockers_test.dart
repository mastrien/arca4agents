import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/models.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/src/rust/frb_generated.dart';
import 'package:mobile/store.dart';
import 'package:mobile/theme.dart';

TaskView _task({bool linked = true}) => TaskView.fromJson({
      'id': 9,
      'title': 'Bloqueada',
      'status': 'CART',
      'daily': false,
      'working_agents': <String>[],
      if (linked) ...{
        'blockers': [
          {'id': 12, 'title': 'Antes', 'done': false},
          {'id': 13, 'title': 'Já feita', 'done': true},
        ],
        'blocked_label': 'bloqueada por #12',
      },
    });

/// Núcleo de mentira: guarda o que a edição mandou.
class _Core implements RustLibApi {
  Map<String, dynamic>? sent;

  @override
  Future<String> crateApiArcaBlockerOptions({required int id}) async => jsonEncode([
        {'id': 20, 'title': 'Comprar tinta', 'project': 'casa'},
        {'id': 21, 'title': 'Lixar', 'project': null},
      ]);

  @override
  Future<void> crateApiArcaEditTask({required int id, required String changes}) async => sent = jsonDecode(changes);

  @override
  dynamic noSuchMethod(Invocation invocation) => throw UnimplementedError('${invocation.memberName}');
}

class _Store extends ArcaStore {
  @override
  Future<void> reload() async {}
}

void main() {
  final core = _Core();
  setUpAll(() => RustLib.initMock(api: core));

  Future<void> pump(WidgetTester tester, Widget child) =>
      tester.pumpWidget(MaterialApp(theme: arcaTheme(Brightness.light), home: Scaffold(body: child)));

  testWidgets('o cartão mostra o que bloqueia a tarefa', (tester) async {
    final store = _Store();
    await pump(tester, TaskCard(store: store, task: _task(), showProject: true));
    expect(find.text('bloqueada por #12'), findsOneWidget);
    await pump(tester, TaskCard(store: store, task: _task(linked: false), showProject: true));
    expect(find.byIcon(Icons.lock_outline), findsNothing);
  });

  testWidgets('a edição manda só as diferenças', (tester) async {
    tester.view.physicalSize = const Size(800, 2000);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final store = _Store();
    Future<void> open() async {
      await pump(
        tester,
        Builder(builder: (context) => TextButton(onPressed: () => showTaskSheet(context, store, task: _task()), child: const Text('abrir'))),
      );
      await tester.tap(find.text('abrir'));
      await tester.pumpAndSettle();
    }

    Future<void> save() async {
      await tester.tap(find.text('Salvar'));
      await tester.pumpAndSettle();
    }

    await open();
    expect(find.text('#13 Já feita · concluída'), findsOneWidget);
    await save();
    expect([core.sent!['add_blockers'], core.sent!['remove_blockers']], [isEmpty, isEmpty]);

    await open();
    await tester.tap(find.byTooltip('Remover #12'));
    await tester.pump();
    await tester.tap(find.text('Escolher uma tarefa'));
    await tester.pumpAndSettle();
    expect(find.text('Antes'), findsOneWidget, reason: 'a que acabou de sair pode voltar');
    expect(find.text('Já feita'), findsNothing);
    await tester.enterText(find.widgetWithText(TextField, 'Buscar tarefa'), 'TINTA');
    await tester.pump();
    expect(find.text('Lixar'), findsNothing);
    expect(find.text('#20 · casa'), findsOneWidget);
    await tester.tap(find.text('Comprar tinta'));
    await tester.pumpAndSettle();
    expect(find.text('#20 Comprar tinta'), findsOneWidget);
    await save();
    expect([core.sent!['add_blockers'], core.sent!['remove_blockers']], [[20], [12]]);
  });
}
