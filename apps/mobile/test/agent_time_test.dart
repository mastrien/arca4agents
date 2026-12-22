// O painel de tempo dos agentes: números do total, de uma semana e de um projeto, o aviso de quando
// ainda não há registro e o layout num celular estreito, nos dois temas. Sem o núcleo em Rust.
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/models.dart';
import 'package:mobile/stats.dart';
import 'package:mobile/store.dart';
import 'package:mobile/theme.dart';

class _FakeStore extends ArcaStore {
  final AgentTime time;
  _FakeStore(this.time);

  @override
  Future<AgentTime> agentTime() async => time;
}

Map<String, dynamic> _cell(String worked, String waited, {String? median, int decisions = 0, double hours = 1.5}) => {
      'worked_hours': hours, 'waited_hours': 0.25, 'worked_label': worked, 'waited_label': waited, //
      'median_wait_label': median, 'decisions': decisions,
    };

Map<String, dynamic> _series(String label, String prefix) => {
      'label': label,
      'weeks': [_cell('$prefix semana 1', 'w1'), _cell('$prefix semana 2', 'w2', median: '9 min', decisions: 4)],
      'total': _cell('$prefix total', '30 min', median: '7 min', decisions: 3),
    };

AgentTime _time({String? since = '2026-12-15'}) => AgentTime.fromJson({
      'since': since,
      'weeks': ['2026-12-14', '2026-12-21'],
      'all': _series('Todos', 'T'),
      'projects': [_series('um projeto com nome bem comprido para caber', 'P'), _series('sem projeto', 'S')],
    });

Future<void> _pump(WidgetTester tester, AgentTime time, Brightness brightness) async {
  tester.view.physicalSize = const Size(360 * 3, 1200 * 3);
  tester.view.devicePixelRatio = 3;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(MaterialApp(
    theme: arcaTheme(brightness),
    home: Scaffold(body: SingleChildScrollView(child: AgentTimePanel(store: _FakeStore(time)))),
  ));
  await tester.pumpAndSettle();
}

void main() {
  for (final brightness in Brightness.values) {
    testWidgets('mostra o total, a semana tocada e o projeto escolhido ($brightness)', (tester) async {
      await _pump(tester, _time(), brightness);
      for (final text in ['T total', '30 min', '7 min', '3']) {
        expect(find.text(text), findsOneWidget);
      }
      expect(find.textContaining('desde 15/12/2026'), findsOneWidget);
      expect(find.textContaining('dois agentes ao mesmo tempo somam'), findsOneWidget);

      await tester.tap(find.text('21/12'), warnIfMissed: false);
      await tester.tapAt(tester.getCenter(find.text('21/12')) - const Offset(0, 40));
      await tester.pumpAndSettle();
      expect(find.text('Semana de 21/12 a 27/12'), findsOneWidget);
      expect(find.text('T semana 2'), findsOneWidget);
      expect(find.text('9 min'), findsOneWidget);

      await tester.tap(find.text('sem projeto'));
      await tester.pumpAndSettle();
      expect(find.text('S semana 2'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });
  }

  testWidgets('sem registro, explica de onde ele vem', (tester) async {
    await _pump(tester, _time(since: null), Brightness.light);
    expect(find.textContaining('Nenhum período recebido ainda'), findsOneWidget);
    expect(find.text('Trabalhando'), findsNothing);
  });
}
