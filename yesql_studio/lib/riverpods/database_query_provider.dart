import 'dart:convert';
import 'dart:io';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:yesql_studio/riverpods/server_provider.dart';

import '../app/data_interop.dart';
import '../data/data.dart';

class QueryStateNotifier extends StateNotifier<String> {
  QueryStateNotifier() : super("");

  void setQueryState(String message) => state = message;

  void addQueryState(String message) => state += "\n$message";
}

final databaseStateMessage = StateNotifierProvider<QueryStateNotifier, String>(
  (ref) => QueryStateNotifier(),
);

final runQuery = AutoDisposeFutureProvider.family<Data, String>((
  ref,
  query,
) async {
  try {
    var serv = ref.watch(serverProvider).server;
    final process = await Process.start('yesql_client', [
      "${serv!.host}:${serv.port}",
      "-r",
    ]);

    process.stdin.write(query);
    await process.stdin.flush();
    await process.stdin.close();

    process.stderr
        .transform(utf8.decoder)
        .listen(
          (mesg) => ref.read(databaseStateMessage.notifier).addQueryState(mesg),
    );
    final output = await process.stdout.transform(utf8.decoder).join();
    if(output.startsWith("Error")) {
      ref.read(databaseStateMessage.notifier).addQueryState(output);
      throw Exception("Query failed");
    }
    Data data = DataInterop.decodeData(output);
    return data;
  } catch (err) {
    ref.read(databaseStateMessage.notifier).addQueryState(err.toString());
    rethrow;
  }
});
