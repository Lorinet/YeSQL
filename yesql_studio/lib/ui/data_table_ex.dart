import 'dart:convert';
import 'dart:math';

import 'package:flutter/material.dart';
import 'package:flutter/src/widgets/framework.dart';
import 'package:flutter_resizable_container/flutter_resizable_container.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:fluttertoast/fluttertoast.dart';
import 'package:phosphor_flutter/phosphor_flutter.dart';
import 'package:trina_grid/trina_grid.dart';
import 'package:yesql_studio/ui/popup.dart';
import 'package:yesql_studio/ui/spacer.dart';

import '../app/colors.dart';
import '../data/data.dart';
import '../riverpods/database_query_provider.dart';
import 'button.dart';

class DataTableEx extends ConsumerStatefulWidget {
  final List<Signature> header;
  final List<List<Data>> rows;
  final bool editable;
  final String? provenienceDatabase;
  final String? provenienceTable;

  const DataTableEx({
    required this.header,
    required this.rows,
    required this.editable,
    required this.provenienceTable,
    required this.provenienceDatabase,
  });

  @override
  ConsumerState<ConsumerStatefulWidget> createState() =>
      _DataTableExState(header, rows, editable);
}

class _DataTableExState extends ConsumerState<DataTableEx> {
  late List<TrinaColumn> columns;
  late List<TrinaRow> rows;
  late TrinaGridStateManager stateManager;
  String? keyColumn;

  _DataTableExState(
    List<Signature> header,
    List<List<Data>> rows,
    bool editable,
  ) {
    columns = List.generate(
      header.length,
      (i) => TrinaColumn(
        title: header[i].name,
        field: header[i].name,
        type: switch (header[i].dataType) {
          DataType.integer => TrinaColumnType.number(format: "#"),
          DataType.float => TrinaColumnType.number(format: "#.####"),
          DataType.logical => TrinaColumnType.boolean(),
          DataType.string => TrinaColumnType.text(),
          DataType.dateTime => TrinaColumnType.dateTime(),
          DataType.none => TrinaColumnType.text(),
          _ => TrinaColumnType.text(),
        },
      ),
    );
    if (editable) {
      for (int i = 0; i < header.length; i++) {
        if (header[i].attributes.key) {
          columns[i].enableRowChecked = true;
          keyColumn = columns[i].field;
          break;
        }
      }
    }

    this.rows = List.generate(
      rows.length,
      (rowi) => TrinaRow(
        cells: Map.fromEntries(
          rows[rowi]
              .asMap()
              .map(
                (coli, dat) => MapEntry(
                  header[coli].name,

                  TrinaCell(value: rows[rowi][coli].data),
                ),
              )
              .entries,
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    return Column(
      children: [
        Container(
          decoration: const BoxDecoration(color: AppColors.backgroundPopup),
          padding: const EdgeInsets.all(6),
          child: Row(
            children: [
              if (widget.editable) ...[
                Button(
                  onPressed: () async {
                    try {
                      List<TrinaRow> selection = stateManager.checkedRows;
                      List<dynamic> ids = [];
                      for (TrinaRow r in selection) {
                        ids.add(r.cells[keyColumn!]!.value);
                      }
                      String query =
                          "use_database \"${widget.provenienceDatabase!}\" >>> write_transaction\n";
                      for (dynamic key in ids) {
                        query +=
                            "yank (\"${widget.provenienceTable!}\", $key)\n";
                      }
                      query += "commit";
                      ref.read(databaseStateMessage.notifier).setQueryState("");

                      Data result = await ref.read(runQuery(query).future);
                      stateManager.removeRows(selection);
                    } catch (err) {
                      ref
                          .read(databaseStateMessage.notifier)
                          .addQueryState(err.toString());
                    }
                  },
                  variant: ButtonVariant.toolbarButton,
                  height: 32,
                  width: 150,
                  icon: PhosphorIcon(
                    PhosphorIconsBold.x,
                    color: AppColors.red,
                    size: 22,
                  ),
                  text: "Delete selection",
                ),
                const WidgetSpacer(width: 6),
                Button(
                  onPressed: () async {
                    try {
                      dynamic maxKey;
                      if (keyColumn != null) {
                        Signature? keySig = widget.header.firstWhere(
                          (sig) => sig.name == keyColumn,
                        );
                        maxKey =
                            (keySig.dataType == DataType.integer ||
                                    keySig.dataType == DataType.float)
                                ? stateManager.rows
                                        .map(
                                          (row) =>
                                              row.cells[keyColumn]!.value
                                                  as num,
                                        )
                                        .reduce(max) +
                                    1
                                : null;
                      }
                      TrinaRow row = TrinaRow(
                        cells: Map.fromEntries(
                          widget.header.map(
                            (sig) => MapEntry(
                              sig.name,
                              TrinaCell(
                                value:
                                    (sig.name == keyColumn)
                                        ? maxKey
                                        : sig.defaultValue,
                              ),
                            ),
                          ),
                        ),
                      );
                      stateManager.appendRows([row]);
                    } catch (err) {
                      ref
                          .read(databaseStateMessage.notifier)
                          .addQueryState(err.toString());
                    }
                  },
                  variant: ButtonVariant.toolbarButton,
                  height: 32,
                  width: 100,
                  icon: PhosphorIcon(
                    PhosphorIconsBold.plus,
                    color: AppColors.green,
                    size: 22,
                  ),
                  text: "Add row",
                ),
                const WidgetSpacer(width: 6),
              ],
              Button(
                onPressed: () async {

                },
                variant: ButtonVariant.toolbarButton,
                height: 32,
                width: 90,
                icon: PhosphorIcon(
                  PhosphorIconsBold.export,
                  color: AppColors.blue,
                  size: 22,
                ),
                text: "Export",
              ),
            ],
          ),
        ),
        Expanded(
          child: TrinaGrid(
            mode: TrinaGridMode.normal,
            onLoaded: (TrinaGridOnLoadedEvent event) {
              stateManager = event.stateManager;
              if (widget.editable) {
                stateManager.setSelectingMode(TrinaGridSelectingMode.row);
              }
            },
            onChanged: (event) async {
              try {
                TrinaRow row = event.row;
                dynamic key = row.cells[keyColumn!]!.value;
                List<MapEntry<String, TrinaCell>> rowFlat =
                    row.cells.entries.toList();
                String rowMap = "";
                for (int i = 0; i < rowFlat.length; i++) {
                  String valXcpd = jsonEncode(rowFlat[i].value.value);
                  if (valXcpd == "null") {
                    valXcpd = "none";
                  }
                  rowMap += "\"${rowFlat[i].key.split('.').last}\": $valXcpd";
                  if (i < rowFlat.length - 1) {
                    rowMap += ", ";
                  }
                }
                String query =
                    """use_database "${widget.provenienceDatabase!}" >>> write_transaction >>> ((yank ("${widget.provenienceTable!}", $key) >>> insert ("${widget.provenienceTable!}", ($rowMap))) /!\\ (insert ("${widget.provenienceTable!}", ($rowMap)))) >>> commit""";

                ref.read(databaseStateMessage.notifier).setQueryState("");

                Data result = await ref.read(runQuery(query).future);
              } catch (err) {
                ref
                    .read(databaseStateMessage.notifier)
                    .addQueryState(err.toString());
              }
            },
            configuration: TrinaGridConfiguration(
              style: TrinaGridStyleConfig(
                oddRowColor: AppColors.background,
                evenRowColor: AppColors.backgroundPopup,
                activatedColor: AppColors.superlightGreen,
                activatedBorderColor: AppColors.greenCode,
                columnTextStyle: TextStyle(
                  fontFamily: "SpaceGrotesk",
                  color: AppColors.orange,
                  fontWeight: FontWeight.w600,
                  fontSize: 18,
                ),
                cellTextStyle: const TextStyle(
                  fontFamily: "FiraCode",
                  fontSize: 16,
                  color: AppColors.darkGreen,
                ),
              ),
              columnSize: TrinaGridColumnSizeConfig(
                autoSizeMode: TrinaAutoSizeMode.scale,
              ),
            ),
            columns: columns,
            rows: rows,
          ),
        ),
      ],
    );
  }
}
