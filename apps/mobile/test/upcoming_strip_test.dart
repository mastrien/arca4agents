// A faixa de próximas datas mostra quantas couberem e conta o resto.
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/models.dart';
import 'package:mobile/screens.dart';

import 'support/fake_core.dart';
import 'support/pump.dart';

void main() {
  final items = [
    UpcomingItemView.fromJson(upcoming(1, 'event', 'Consulta', 0)),
    UpcomingItemView.fromJson(upcoming(2, 'birthday', 'Ana', 0)),
    UpcomingItemView.fromJson(upcoming(3, 'task', 'Conta', -1)),
    for (var i = 4; i <= 6; i++) UpcomingItemView.fromJson(upcoming(i, 'event', 'Evento $i', i)),
  ];

  Future<void> pumpStrip(WidgetTester tester, double width, {VoidCallback? onTap}) => pumpScreen(
        tester,
        Align(
          alignment: Alignment.topLeft,
          child: SizedBox(width: width, child: UpcomingStrip(items: items, onTap: onTap ?? () {})),
        ),
      );

  testWidgets('larga, mostra no máximo quatro; estreita, menos', (tester) async {
    tester.view.physicalSize = const Size(1600, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await pumpStrip(tester, 1500);
    expect(find.textContaining('Evento 4'), findsOneWidget);
    expect(find.textContaining('Evento 5'), findsNothing);
    expect(find.text('+2'), findsOneWidget);

    await pumpStrip(tester, 330);
    expect(find.textContaining('Consulta'), findsOneWidget);
    expect(find.textContaining('Evento 4'), findsNothing);
    expect(find.text('+5'), findsOneWidget);

    await pumpStrip(tester, 130);
    expect(find.text('+6'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('o toque abre as datas', (tester) async {
    var taps = 0;
    await pumpStrip(tester, 400, onTap: () => taps++);
    await tester.tap(find.byType(UpcomingStrip));
    expect(taps, 1);
  });
}
