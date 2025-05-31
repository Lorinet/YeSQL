import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:fluttertoast/fluttertoast.dart';
import 'package:phosphor_flutter/phosphor_flutter.dart';
import 'package:yesql_studio/app/fonts.dart';
import 'package:yesql_studio/riverpods/database_query_provider.dart';
import 'package:yesql_studio/riverpods/server_provider.dart';
import 'package:yesql_studio/ui/button.dart';
import 'package:yesql_studio/ui/popup.dart';
import 'package:yesql_studio/ui/spacer.dart';

import '../../app/colors.dart';
import '../../data/server.dart';

class Toolbar extends ConsumerWidget implements PreferredSizeWidget {
  final Server server;
  final FToast ftoast;

  const Toolbar({super.key, required this.server, required this.ftoast});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    Server? server = ref.watch(serverProvider).server;
    return AppBar(
      automaticallyImplyLeading: false,
      title: Row(
        crossAxisAlignment: CrossAxisAlignment.center,
        children: [
          PhosphorIcon(
            PhosphorIconsBold.database,
            color: AppColors.darkGreen,
            size: 28,
          ),
          const WidgetSpacer(width: 6),
          Text("YeSQL Studio", style: AppFonts.toolbarTitle),
          if (server != null) ...[
            const WidgetSpacer(width: 16),
            Padding(
              padding: const EdgeInsets.only(top: 4),
              child: Text(
                "${server.host}",
                style: AppFonts.code.copyWith(
                  color: AppColors.gray,
                  fontWeight: FontWeight.w500,
                  fontSize: 18,
                ),
              ),
            ),
            const WidgetSpacer(width: 4),
            Padding(
              padding: const EdgeInsets.only(top: 4),
              child: Text(
                " >>=",
                style: AppFonts.code.copyWith(
                  color: AppColors.darkGreen,
                  fontWeight: FontWeight.w700,
                  fontSize: 18,
                ),
              ),
            ),
            const WidgetSpacer(width: 18),
            ref
                .watch(getDatabases)
                .when(
                  data: (databases) {
                    List<String> dbs = ["Select database"];
                    dbs.addAll(databases);
                    return Padding(
                      padding: const EdgeInsets.only(top: 4),
                      child: Row(
                        children: [
                          DropdownButtonHideUnderline(
                            child: Container(
                              decoration: BoxDecoration(
                                borderRadius: BorderRadius.circular(12),
                                color: AppColors.greenCode,
                              ),
                              child: DropdownButton<String>(
                                icon: const PhosphorIcon(
                                  PhosphorIconsBold.caretDoubleDown,
                                  color: AppColors.superlightGreen,
                                  size: 22,
                                ),
                                style: AppFonts.code.copyWith(
                                  color: AppColors.superlightGreen,
                                  fontWeight: FontWeight.w500,
                                  fontSize: 18,
                                ),
                                dropdownColor: AppColors.darkGreen,
                                isDense: true,
                                borderRadius: BorderRadius.circular(12),
                                padding: const EdgeInsets.only(
                                  left: 12,
                                  right: 8,
                                  top: 10,
                                  bottom: 10,
                                ),

                                value: ref.watch(selectedDatabase),
                                onChanged: (db) {
                                  try {
                                    ref
                                        .read(selectedDatabase.notifier)
                                        .setSelectedDatabase(db);
                                  } catch (err) {
                                    ftoast.showToast(
                                      child: Popup(
                                        success: false,
                                        text: err.toString(),
                                      ),
                                    );
                                  }
                                },
                                items:
                                    dbs
                                        .asMap()
                                        .map(
                                          (i, db) => MapEntry(
                                            i,
                                            DropdownMenuItem(
                                              value: i == 0 ? null : db,
                                              child: Padding(
                                                padding: const EdgeInsets.only(
                                                  right: 10,
                                                ),
                                                child: Text(db),
                                              ),
                                            ),
                                          ),
                                        )
                                        .values
                                        .toList(),
                              ),
                            ),
                          ),
                          const WidgetSpacer(width: 6),
                          Text(
                            " <==> ",
                            style: AppFonts.code.copyWith(
                              color: AppColors.darkGreen,
                              fontWeight: FontWeight.w700,
                              fontSize: 18,
                            ),
                          ),
                          const WidgetSpacer(width: 6),
                          Button(
                            width: 45,
                            height: 45,
                            variant: ButtonVariant.mainToolbarButton,
                            icon: PhosphorIcon(
                              PhosphorIconsBold.arrowsClockwise,
                              color: AppColors.superlightGreen,
                              size: 24,
                            ),
                            onPressed: () {
                              ref.read(databaseStateMessage.notifier).setQueryState("");
                              ref.refresh(getDatabases);
                              ref.refresh(getTables);
                            },
                          ),
                          const WidgetSpacer(width: 6),
                          Button(
                            width: 45,
                            height: 45,
                            variant: ButtonVariant.mainToolbarBlueButton,
                            icon: PhosphorIcon(
                              PhosphorIconsBold.folderOpen,
                              color: AppColors.superlightGreen,
                              size: 24,
                            ),
                            onPressed: () {
                              throw "Unimplemented";
                            },
                          ),
                          const WidgetSpacer(width: 6),
                          Button(
                            width: 45,
                            height: 45,
                            variant: ButtonVariant.mainToolbarOrangeButton,
                            icon: PhosphorIcon(
                              PhosphorIconsBold.plus,
                              color: Colors.white,
                              size: 24,
                            ),
                            onPressed: () {
                              throw "Unimplemented";
                            },
                          ),
                        ],
                      ),
                    );
                  },

                  loading: () => const CircularProgressIndicator(),
                  error: (err, _) {
                    WidgetsBinding.instance.addPostFrameCallback(
                      (a) => ftoast.showToast(
                        child: Popup(
                          success: false,
                          text: "Failed to query databases",
                        ),
                      ),
                    );
                    return Container();
                  },
                ),
          ],
        ],
      ),
      elevation: 0,
      backgroundColor: AppColors.lightGreen,
    );
  }

  @override
  Size get preferredSize => const Size.fromHeight(58);
}
