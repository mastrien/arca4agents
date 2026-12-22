import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/models.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/store.dart';
import 'package:mobile/theme.dart';

Map<String, dynamic> _json(int id, [Map<String, dynamic> extra = const {}]) => {
      'id': id,
      'title': 'Tarefa $id',
      'status': 'CART',
      'daily': false,
      'working_agents': <String>[],
      ...extra,
    };

void main() {
  testWidgets('o cartão mostra a idade e aceita JSON sem o campo', (tester) async {
    final store = ArcaStore();
    await tester.pumpWidget(MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Scaffold(
        body: Column(children: [
          TaskCard(store: store, task: TaskView.fromJson(_json(1, {'age_label': 'há 2 semanas'})), showProject: false),
          TaskCard(store: store, task: TaskView.fromJson(_json(2)), showProject: false),
        ]),
      ),
    ));
    expect(find.text('Tarefa 2'), findsOneWidget);
    expect(find.text('há 2 semanas'), findsOneWidget);
    expect(find.byIcon(Icons.schedule), findsOneWidget);
  });
}
