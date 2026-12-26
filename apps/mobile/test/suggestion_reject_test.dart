import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/models.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/src/rust/frb_generated.dart';
import 'package:mobile/store.dart';
import 'package:mobile/theme.dart';

/// Núcleo de mentira: guarda o que a rejeição mandou.
class _Core implements RustLibApi {
  final calls = <(int, String?)>[];

  @override
  Future<void> crateApiArcaRejectSuggestion({required int id, String? reason}) async => calls.add((id, reason));

  @override
  dynamic noSuchMethod(Invocation invocation) => throw UnimplementedError('${invocation.memberName}');
}

class _Store extends ArcaStore {
  @override
  Future<void> reload() async {}
}

final _suggestion = SuggestionView.fromJson({
  'id': 7,
  'task_id': 12,
  'task_title': 'Revisar capítulo',
  'agent': 'codex',
  'summary': 'apagar',
  'reason': null,
  'notes': null,
  'created_label': 'agora',
});

void main() {
  final core = _Core();
  setUpAll(() => RustLib.initMock(api: core));
  setUp(core.calls.clear);

  Future<void> open(WidgetTester tester) async {
    final store = _Store();
    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Scaffold(
        body: Builder(builder: (context) => TextButton(onPressed: () => rejectSuggestion(context, store, _suggestion), child: const Text('abrir'))),
      ),
    ));
    await tester.tap(find.text('abrir'));
    await tester.pumpAndSettle();
  }

  testWidgets('rejeita com o motivo digitado, sem espaços nas pontas', (tester) async {
    await open(tester);
    expect(find.text('codex propõe apagar #12 Revisar capítulo'), findsOneWidget);
    await tester.enterText(find.byType(TextField), '  ainda vou usar  ');
    await tester.tap(find.widgetWithText(FilledButton, 'Rejeitar'));
    await tester.pumpAndSettle();
    expect(core.calls, [(7, 'ainda vou usar')]);
  });

  testWidgets('motivo em branco vira nenhum', (tester) async {
    await open(tester);
    await tester.enterText(find.byType(TextField), '   ');
    await tester.tap(find.widgetWithText(FilledButton, 'Rejeitar'));
    await tester.pumpAndSettle();
    expect(core.calls, [(7, null)]);
  });

  testWidgets('cancelar não rejeita', (tester) async {
    await open(tester);
    await tester.tap(find.text('Cancelar'));
    await tester.pumpAndSettle();
    expect(core.calls, isEmpty);
  });
}
