use super::*;

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Invite {
    #[schema(pattern = "^[a-z0-9_.-]{3,64}$")]
    login: String,
    may_create: bool,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Reset {
    user: Uuid,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Complete {
    #[schema(pattern = "^[0-9a-f]{64}$", write_only)]
    code: String,
    /// At least 15 characters and no more than 256 UTF-8 bytes.
    #[schema(min_length = 15, max_length = 256, write_only)]
    password: String,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Login {
    #[schema(pattern = "^[a-z0-9_.-]{3,64}$")]
    login: String,
    /// At least 15 characters and no more than 256 UTF-8 bytes.
    #[schema(min_length = 15, max_length = 256, write_only)]
    password: String,
}
#[derive(Serialize, ToSchema)]
pub(crate) struct Session {
    id: Uuid,
    administrator: bool,
    may_create: bool,
}
#[derive(Serialize, ToSchema)]
pub(crate) struct Secret {
    pub id: Uuid,
    pub secret: String,
}
#[derive(Serialize, ToSchema)]
pub(crate) struct Id {
    pub id: Uuid,
}

impl Context {
    pub async fn invite(self, body: Invite) -> Result<Secret> {
        let mut tx = self.begin(None).await?;
        let admin = self.account(&mut tx).await?;
        if !admin.admin {
            return self
                .reject(tx, Some(admin.id), "enroll", Error::Denied)
                .await;
        }

        let (secret, hash) = issue()?;
        let id=sqlx::query_scalar(
            "INSERT INTO core.accounts(id,login,may_create,code_hash,code_until)
            VALUES($1,$2,$3,$4,clock_timestamp()+interval '15 minutes')
            ON CONFLICT(login) DO UPDATE SET code_hash=excluded.code_hash,code_until=excluded.code_until
            WHERE core.accounts.password_hash IS NULL AND core.accounts.may_create=excluded.may_create RETURNING id",
        )
        .bind(Uuid::now_v7())
        .bind(body.login)
        .bind(body.may_create)
        .bind(hash)
        .fetch_optional(&mut *tx).await?.ok_or(Error::Conflict)?;
        self.audit(&mut tx, Some(admin.id), Some(id), "enroll", true)
            .await?;
        tx.commit().await?;
        Ok(Secret { id, secret })
    }
    pub async fn reset(self, body: Reset) -> Result<Secret> {
        let mut tx = self.begin(None).await?;
        let admin = self.account(&mut tx).await?;
        if !admin.admin {
            return self
                .reject(tx, Some(admin.id), "reset", Error::Denied)
                .await;
        }
        let (secret, hash) = issue()?;
        let result=sqlx::query("UPDATE core.accounts SET code_hash=$1,code_until=clock_timestamp()+interval '15 minutes'
             WHERE id=$2 AND NOT administrator AND password_hash IS NOT NULL")
             .bind(hash).bind(body.user).execute(&mut *tx).await?;
        if result.rows_affected() != 1 {
            return self
                .reject(tx, Some(admin.id), "reset", Error::Invalid)
                .await;
        }
        self.audit(&mut tx, Some(admin.id), Some(body.user), "reset", true)
            .await?;
        tx.commit().await?;
        Ok(Secret {
            id: body.user,
            secret,
        })
    }
    pub async fn enroll(self, body: Complete) -> Result<Id> {
        self.complete(body, false).await
    }
    pub async fn recover(self, body: Complete) -> Result<Id> {
        self.complete(body, true).await
    }
    async fn complete(self, body: Complete, recovery: bool) -> Result<Id> {
        let code = digest(&body.code)?;
        let mut tx = self.begin(None).await?;
        let action = if recovery { "recover" } else { "activate" };
        let Some(id) = sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM core.accounts WHERE code_hash=$1
            AND code_until>clock_timestamp() AND (password_hash IS NOT NULL)=$2 FOR UPDATE",
        )
        .bind(code)
        .bind(recovery)
        .fetch_optional(&mut *tx)
        .await?
        else {
            return self.reject(tx, None, action, Error::Unauthorized).await;
        };
        let hash = password(body.password, None).await?;
        let changed = sqlx::query(
            "UPDATE core.accounts SET password_hash=$1,generation=generation+1,
            code_hash=NULL,code_until=NULL WHERE id=$2 AND code_until>clock_timestamp()",
        )
        .bind(hash)
        .bind(id)
        .execute(&mut *tx)
        .await?;
        if changed.rows_affected() != 1 {
            return self.reject(tx, None, action, Error::Unauthorized).await;
        }
        self.audit(&mut tx, Some(id), Some(id), action, true)
            .await?;
        tx.commit().await?;
        Ok(Id { id })
    }

    pub async fn login(self, body: Login) -> Result<Secret> {
        let mut tx = self.begin(None).await?;
        let user = sqlx::query_as::<_, (Uuid, String, i64)>(
            "SELECT id,password_hash,generation FROM core.accounts
            WHERE login=$1 AND password_hash IS NOT NULL FOR SHARE",
        )
        .bind(body.login)
        .fetch_optional(&mut *tx)
        .await?;
        let verify = user.as_ref().map(|(_, hash, _)| hash.clone());
        // Unknown logins consume the same Argon2 work as a verification.
        let attempt = password(body.password, verify).await;
        if let Err(e @ (Error::Busy | Error::Unavailable)) = attempt {
            return Err(e);
        }
        let Some((id, _, generation)) = user.filter(|_| attempt.is_ok()) else {
            return self.reject(tx, None, "login", Error::Unauthorized).await;
        };
        let (secret, hash) = issue()?;
        sqlx::query(
            "INSERT INTO core.sessions(digest,account,generation,expires)
            VALUES($1,$2,$3,clock_timestamp()+interval '8 hours')",
        )
        .bind(hash)
        .bind(id)
        .bind(generation)
        .execute(&mut *tx)
        .await?;
        self.audit(&mut tx, Some(id), None, "login", true).await?;
        tx.commit().await?;
        Ok(Secret { id, secret })
    }
    pub async fn session(self, _: ()) -> Result<Session> {
        let mut tx = self.begin(None).await?;
        let a = self.account(&mut tx).await?;
        tx.commit().await?;
        Ok(Session {
            id: a.id,
            administrator: a.admin,
            may_create: a.create,
        })
    }
    pub async fn logout(self, _: ()) -> Result<Id> {
        let mut tx = self.begin(None).await?;
        let a = self.account(&mut tx).await?;
        sqlx::query("DELETE FROM core.sessions WHERE digest=$1 AND account=$2")
            .bind(bearer(&self.headers)?)
            .bind(a.id)
            .execute(&mut *tx)
            .await?;
        self.audit(&mut tx, Some(a.id), None, "logout", true)
            .await?;
        tx.commit().await?;
        Ok(Id { id: a.id })
    }
}

// Only the offline migration login can provision the admin or run recovery.
// The password comes from a private input stream, never command arguments.
pub async fn offline(pool: PgPool, args: &[String], input: String) -> Result<()> {
    let ctx = Context {
        pool,
        request: Uuid::now_v7(),
        headers: HeaderMap::new(),
        op: None,
        target: None,
        after: None,
    };
    let id = |s: &String| Uuid::parse_str(s).map_err(|_| Error::Invalid);
    let scope = match args {
        [cmd, op, _] if cmd == "recover-manager" => Some(id(op)?),
        _ => None,
    };
    let mut tx = ctx.begin(scope).await?;
    if !sqlx::query_scalar::<_, bool>("SELECT current_user='muninn_migration'")
        .fetch_one(&mut *tx)
        .await?
    {
        return Err(Error::Denied);
    }
    match args {
        [cmd, login] if cmd == "bootstrap" || cmd == "recover-admin" => {
            let hash = password(input, None).await?;
            let uid = if cmd == "bootstrap" {
                sqlx::query_scalar(
                    "INSERT INTO core.accounts(id,login,password_hash,administrator)
                    VALUES($1,$2,$3,true) ON CONFLICT DO NOTHING RETURNING id",
                )
                .bind(Uuid::now_v7())
                .bind(login)
                .bind(hash)
                .fetch_optional(&mut *tx)
                .await?
            } else {
                sqlx::query_scalar(
                    "UPDATE core.accounts SET password_hash=$1,generation=generation+1
                WHERE login=$2 AND administrator RETURNING id",
                )
                .bind(hash)
                .bind(login)
                .fetch_optional(&mut *tx)
                .await?
            };
            let Some(uid) = uid else {
                return ctx
                    .reject(tx, None, "offline_account", Error::Conflict)
                    .await;
            };
            ctx.audit(
                &mut tx,
                None,
                Some(uid),
                if cmd == "bootstrap" {
                    "bootstrap"
                } else {
                    "recover_admin"
                },
                true,
            )
            .await?;
        }
        [_, _, user] if scope.is_some() => {
            let uid = id(user)?;
            sqlx::query("SELECT operation_id FROM core.operations WHERE operation_id=core.scope() FOR UPDATE").fetch_one(&mut *tx).await?;
            let changed=sqlx::query("INSERT INTO core.members(operation_id,account,role)
                SELECT core.scope(),id,'manager' FROM core.accounts WHERE id=$1 AND password_hash IS NOT NULL
                ON CONFLICT(operation_id,account) DO UPDATE SET role='manager',revoked=false")
                .bind(uid).execute(&mut *tx).await?;
            if changed.rows_affected() != 1 {
                return ctx
                    .reject(tx, None, "recover_manager", Error::Invalid)
                    .await;
            }
            ctx.audit(&mut tx, None, Some(uid), "recover_manager", true)
                .await?;
        }
        _ => return Err(Error::Invalid),
    }
    tx.commit().await?;
    Ok(())
}
